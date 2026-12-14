"""Writes RELEASE_NOTES.md for the release workflow.

Collects the commits and the code changes since the previous version tag. With
a GEMINI_API_KEY it asks Gemini to turn them into plain-language notes for
players; without one, or if the call fails, it lists the commit messages by
kind instead.

Commits come in two styles and both are sorted: the project's own plain
sentences ("Add X", "Fix Y", "Make Z faster") by their first word, and
prefixed ones from contributors ("feat: add X", "fix: Y") by their prefix.
Commits that only touch CI, docs or tests are left out. Commits from someone
else's pull request are credited to them (this needs the gh CLI and GH_TOKEN;
without them the notes are made the same way, just without the credits).
"""

import datetime
import json
import os
import re
import subprocess
import time

# --- CONFIGURATION ---
NOISE_DIRS = ['.github/', '.githooks/', '.claude/', 'scripts/', 'docs/', 'tests/', 'target/', 'output/']
NOISE_FILES = ['README.md', 'LICENSE', '.gitignore', '.gitattributes', 'Cargo.lock']
FEATURES, FIXES, IMPROVEMENTS = "🚀 Features", "🐞 Bug Fixes", "🛠️ Improvements"
CATEGORIES = [FEATURES, FIXES, IMPROVEMENTS]
# prefixed commits ("feat: ..."); docs:, ci:, chore:, test:, build: and the like are left out
PREFIXES = {'feat': FEATURES, 'feature': FEATURES, 'fix': FIXES, 'bugfix': FIXES,
            'perf': IMPROVEMENTS, 'refactor': IMPROVEMENTS, 'improve': IMPROVEMENTS}
# plain commits ("Add ...") by their first word; any other first word counts as an improvement
FEATURE_VERBS = {'add', 'show', 'support', 'find', 'introduce', 'allow', 'let', 'enable', 'new', 'list', 'include'}
FIX_VERBS = {'fix', 'correct', 'resolve', 'prevent', 'repair'}
# plain commits starting with one of these are housekeeping, whatever files they touch
HOUSEKEEPING = {'ci', 'cd', 'doc', 'docs', 'readme', 'release', 'bump', 'test', 'tests', 'workflow', 'build',
                'typo', 'lint', 'chore', 'merge', 'revert', 'wip', 'initial'}
APP_KEYWORDS = ['logic', 'fix', 'bug', 'feat', 'add', 'new', 'resolv', 'prevent', 'save', 'empire', 'planet',
                'colony', 'colon', 'habitab', 'terraform', 'megastructure', 'research', 'tech', 'tree', 'economy',
                'market', 'fleet', 'military', 'war', 'federation', 'brief', 'export', 'dashboard', 'alert',
                'ui', 'view', 'accura', 'crash', 'speed', 'faster']
NOISE_KEYWORDS = ['ci', 'workflow', 'github', 'action', 'pipeline', 'devops', 'doc', 'readme', 'comment', 'manual',
                  'help', 'guide', 'wiki', 'build', 'package', 'dist', 'release', 'version', 'bump', 'test',
                  'screenshot', 'licen']


def is_noise(path):
    """Files players never see: CI, docs, tests, test snapshots and repository housekeeping."""
    return (any(path.startswith(d) for d in NOISE_DIRS) or path in NOISE_FILES
            or '/tests/' in path or path.endswith('.snap'))


def get_last_tag():
    try:
        # The latest tag reachable from the parent of the tagged commit: the previous release.
        return subprocess.check_output(['git', 'describe', '--tags', '--abbrev=0', 'HEAD^'],
                                       stderr=subprocess.STDOUT).decode().strip()
    except subprocess.CalledProcessError:
        return None


def get_app_relevant_files():
    try:
        all_files = subprocess.check_output(['git', 'ls-files']).decode().split('\n')
        return [f for f in all_files if f and not is_noise(f)]
    except Exception:
        return []


def get_git_diff(since_tag, files):
    if not files:
        return ""
    try:
        tag_ref = since_tag if since_tag else '4b825dc642cb6eb9a060e54bf8d69288fbee4904'
        diff_cmd = ['git', 'diff', f'{tag_ref}..HEAD', '--'] + files
        return subprocess.check_output(diff_cmd).decode('utf-8', errors='ignore')
    except Exception:
        return ""


def has_word(text, words):
    """Whether the text has one of these words. Longer ones may start a word ('colon' finds 'colony');
    short ones must be the whole word, give or take an ending ('fix' finds 'fixes', 'ci' isn't in 'species')."""
    for w in words:
        pattern = r'\b' + re.escape(w) + (r'(s|es|ed|ing)?\b' if len(w) <= 3 else '')
        if re.search(pattern, text):
            return True
    return False


def first_word(text):
    """The first word, lowercased, without a trailing s/es/ed ('Adds' -> 'add', 'Fixed' -> 'fix')."""
    m = re.match(r'[A-Za-z]+', text)
    word = m.group(0).lower() if m else ''
    for end in ('es', 'ed', 's'):
        if word.endswith(end) and word[:-len(end)] in FEATURE_VERBS | FIX_VERBS:
            return word[:-len(end)]
    return word


def tidy(text):
    """'find Steam on macOS (#2).' -> 'Find Steam on macOS'."""
    text = re.sub(r'\s*\(#\d+\)\s*$', '', text.strip()).rstrip('.').strip()
    return text[:1].upper() + text[1:]


def classify(msg, files):
    """(category, text) for a commit, or None when players wouldn't notice it."""
    is_app_relevant = any(not is_noise(f) for f in files)
    match = re.match(r'^(\w+)(\(.*?\))?!?:\s*(.+)$', msg)
    if match:
        prefix, body = match.group(1).lower(), match.group(3)
        cat = PREFIXES.get(prefix)
        if not cat or (cat == IMPROVEMENTS and not is_app_relevant):
            return None
        # a fix: or feat: that only reads as CI, docs or tests is left out
        if has_word(body.lower(), NOISE_KEYWORDS) and not has_word(body.lower(), APP_KEYWORDS):
            return None
        return cat, tidy(body)
    verb = first_word(msg)
    if not is_app_relevant or verb in HOUSEKEEPING:
        return None
    cat = FIXES if verb in FIX_VERBS else FEATURES if verb in FEATURE_VERBS else IMPROVEMENTS
    return cat, tidy(msg)


def github_repo():
    """'owner/name' of the repository, from Actions or the gh CLI; None if neither knows."""
    repo = os.getenv('GITHUB_REPOSITORY', '').strip()
    if repo:
        return repo
    try:
        return subprocess.check_output(['gh', 'repo', 'view', '--json', 'nameWithOwner', '-q', '.nameWithOwner'],
                                       stderr=subprocess.DEVNULL).decode().strip() or None
    except (OSError, subprocess.CalledProcessError):
        return None


def pull_request_of(repo, sha):
    """(number, author login) of the merged pull request a commit came from, or None."""
    if not repo:
        return None
    try:
        out = subprocess.check_output(['gh', 'api', f'repos/{repo}/commits/{sha}/pulls'],
                                      stderr=subprocess.DEVNULL, timeout=30).decode('utf-8', errors='ignore')
        prs = [p for p in json.loads(out) if p.get('merged_at')]
    except (OSError, ValueError, subprocess.CalledProcessError, subprocess.TimeoutExpired):
        return None
    return (prs[0]['number'], prs[0]['user']['login']) if prs else None


def get_processed_commits(since_tag, repo=None):
    """{category: [text]} oldest first, and [(login, text, number)] for pull requests by others."""
    git_cmd = ['git', 'log', '--reverse', '--no-merges', f'{since_tag}..HEAD' if since_tag else 'HEAD',
               '--pretty=format:COMMIT:%H|%s', '--name-only']
    processed = {cat: [] for cat in CATEGORIES}
    credits = []
    try:
        output = subprocess.check_output(git_cmd).decode('utf-8', errors='ignore').strip()
    except Exception:
        return processed, credits

    owner = repo.split('/')[0].lower() if repo else None
    for block in re.split(r'\n?COMMIT:', output):
        if not block.strip():
            continue
        lines = block.strip().split('\n')
        sha, msg = lines[0].split('|', 1)
        files = [f for f in lines[1:] if f.strip()]
        found = classify(msg, files)
        if not found:
            continue
        cat, text = found
        pr = pull_request_of(repo, sha)
        if not pr:
            m = re.search(r'\(#(\d+)\)\s*$', msg)
            pr = (int(m.group(1)), None) if m else None
        if pr:
            text = f"{text} (#{pr[0]})"
            login = pr[1]
            if login and login.lower() != owner and not login.endswith('[bot]'):
                credits.append((login, text, pr[0]))
        if text not in processed[cat]:
            processed[cat].append(text)
    return processed, credits


def credits_section(credits):
    """Thanks to everyone outside the project whose pull request is in this release."""
    if not credits:
        return ""
    lines = []
    for login, text, _ in sorted(set(credits), key=lambda c: c[2]):
        lines.append(f"- @{login}: {text}")
    return "### 🙌 Contributors\nThanks to everyone who sent a pull request for this release:\n" + "\n".join(lines) + "\n"


FLASH_ALIAS = 'gemini-flash-latest'


def pick_models(client):
    """Gemini Flash models this key can use, best first.

    Model names change as Google releases and retires models, so they are read
    from the API instead of hard-coded: the "latest" alias first, then stable
    Flash models newest first, then preview ones. GEMINI_MODEL overrides it.
    """
    override = os.getenv("GEMINI_MODEL", "").strip()
    if override:
        return [override]
    try:
        names = [m.name.split('/')[-1] for m in client.models.list()
                 if 'generateContent' in (m.supported_actions or [])]
    except Exception as e:
        print(f"[WARNING] Could not list Gemini models ({e}). Trying {FLASH_ALIAS}.")
        return [FLASH_ALIAS]

    def version(name):
        m = re.match(r'^gemini-(\d+)(?:\.(\d+))?-flash', name)
        return (int(m.group(1)), int(m.group(2) or 0)) if m else (0, 0)

    stable = [n for n in names if re.fullmatch(r'gemini-\d+(\.\d+)?-flash', n)]
    preview = [n for n in names if re.fullmatch(r'gemini-\d+(\.\d+)?-flash-preview(-[\w-]+)?', n)]
    ordered = ([FLASH_ALIAS] if FLASH_ALIAS in names else []) \
        + sorted(stable, key=version, reverse=True) \
        + sorted(preview, key=version, reverse=True)
    if not ordered:
        print(f"[WARNING] No Gemini Flash model found among {len(names)} models. Trying {FLASH_ALIAS}.")
        return [FLASH_ALIAS]
    return ordered[:4]


def generate_ai_notes(diff, commit_summary, api_key, features=""):
    if not api_key:
        print("[INFO] No GEMINI_API_KEY found. Skipping AI generation.")
        return None
    if not diff and not commit_summary:
        print("[INFO] No changes found to summarize. Skipping AI.")
        return None
    try:
        from google import genai
        from google.genai import types
    except ImportError:
        print("[WARNING] google-genai is not installed. Skipping AI generation.")
        return None

    try:
        # v1beta serves every model, including the "-latest" aliases that the stable v1 API lacks.
        client = genai.Client(api_key=api_key, http_options=types.HttpOptions(api_version='v1beta'))
    except Exception as e:
        print(f"[ERROR] Could not start the Gemini client: {e}")
        return None
    models = pick_models(client)
    print(f"[INFO] Gemini models to try: {', '.join(models)}")

    first_release = ""
    if features:
        first_release = f"""
            3. FIRST RELEASE: there is no earlier release, so the changes above are the whole app. Use this
            feature list from the README to describe what the app offers, under 🚀 Features:
            {features[:4000]}
"""
    prompt = f"""
            You are a senior product manager. Generate professional, user-friendly release notes for "Stellaris Overseer",
            a read-only companion app for the game Stellaris that shows a dashboard of the player's empire from their saves.

            INPUT DATA:
            1. GIT DIFF (Technical changes):
            {diff[:30000]}

            2. COMMIT MESSAGES (Developer intent, already grouped by kind; a "(#2)" at the end is a pull request):
            {commit_summary}
{first_release}
            STRICT RULES FOR CONTENT:
            - Use ONLY simple, non-technical language that a regular Stellaris player would understand.
            - NEVER mention code terms, function names, file names, or technical jargon (e.g., no 'refactored', 'struct', 'parser', 'serde').
            - Focus on the practical BENEFIT to the player (e.g., "You can now see X" or "Fixed wrong Y on the Z view").
            - Categories: 🚀 Features, 🐞 Bug Fixes, 🛠️ Improvements (Use 'Improvements' instead of 'Refactors' for users).
            - Keep a pull request number such as (#2) at the end of the bullet it belongs to.
            - Do NOT add a contributors or thanks section; it is added separately.
            - Format: Return ONLY the categories and bullet points. No intro or outro.
            """

    for model in models:
        # Retry once on a transient error (rate limit, overload); move to the next model if this one is missing.
        for attempt in range(2):
            try:
                if attempt > 0:
                    print(f"[INFO] Retrying {model} (Attempt {attempt + 1})...")
                    time.sleep(10)  # Longer wait for quota reset
                print(f"[INFO] Contacting Google Gemini API ({model}) for synthesis...")
                response = client.models.generate_content(model=model, contents=prompt)
                text = (response.text or "").strip()
                if text:
                    return text
                print(f"[WARNING] {model} returned no text.")
                break
            except Exception as e:
                msg = str(e)
                if "404" in msg or "NOT_FOUND" in msg:
                    print(f"[WARNING] {model} is not available ({msg[:200]}). Trying the next model.")
                    break
                if any(code in msg for code in ("429", "500", "503", "RESOURCE_EXHAUSTED", "UNAVAILABLE")) and attempt == 0:
                    print(f"[WARNING] API encountered an issue ({msg[:200]}). Waiting to retry...")
                    continue
                print(f"[ERROR] Gemini API call failed: {msg[:300]}")
                return None
    print("[ERROR] No Gemini model produced release notes.")
    return None


def readme_features():
    """The README's feature list, used to describe the app in its first release."""
    try:
        text = open('README.md', encoding='utf-8').read()
        start = text.index('## Features')
        end = text.index('\n## ', start + 1)
        return text[start:end].strip()
    except (OSError, ValueError):
        return ""


def generate_notes():
    last_tag = get_last_tag()
    api_key = os.getenv("GEMINI_API_KEY")

    print(f"[INFO] Analyzing repository state since: {last_tag if last_tag else 'beginning'}")

    # Pre-process commit data
    commits_data, credits = get_processed_commits(last_tag, github_repo())
    commit_summary = ""
    for cat, items in commits_data.items():
        if items:
            commit_summary += f"{cat}:\n" + "\n".join([f"- {i}" for i in items]) + "\n"

    # Fetch code diffs for AI analysis
    app_files = get_app_relevant_files()
    diff = get_git_diff(last_tag, app_files)

    # Attempt AI synthesis
    ai_body = generate_ai_notes(diff, commit_summary, api_key, "" if last_tag else readme_features())

    if ai_body and any(mark in ai_body for mark in ("###", *(c.split()[0] for c in CATEGORIES))):
        print("[SUCCESS] Release notes synthesized by Gemini.")
        body = ai_body
    else:
        print("[INFO] Falling back to rule-based filtering logic.")
        body = ""
        for cat, items in commits_data.items():
            if items:
                body += f"### {cat}\n"
                for item in items:
                    body += f"- {item}\n"
                body += "\n"

    now = datetime.datetime.now().strftime('%B %d, %Y')
    final_notes = f"## 📦 Release ({now})\n\n"
    if not body.strip():
        final_notes += "No major application changes in this release."
    else:
        final_notes += body.rstrip() + "\n"
    if credits:
        final_notes += "\n" + credits_section(credits)

    return final_notes


if __name__ == "__main__":
    notes = generate_notes()
    with open("RELEASE_NOTES.md", "w", encoding="utf-8") as f:
        f.write(notes)
    print("[INFO] Final release notes written to RELEASE_NOTES.md")
