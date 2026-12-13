"""Writes RELEASE_NOTES.md for the release workflow.

Collects the commits and the code changes since the previous version tag. With
a GEMINI_API_KEY it asks Gemini to turn them into plain-language notes for
players; without one, or if the call fails, it groups the commit messages by
their prefix (feat:, fix:, refactor:) instead.
"""

import datetime
import os
import re
import subprocess
import time

# --- CONFIGURATION ---
NOISE_DIRS = ['.github/', '.claude/', 'scripts/', 'docs/', 'tests/', 'target/', 'output/']
NOISE_FILES = ['README.md', 'LICENSE', '.gitignore', '.gitattributes', 'Cargo.lock']
MAPPINGS = {
    'feat': "🚀 Features",
    'fix': "🐞 Bug Fixes",
    'refactor': "🛠️ Refactors"
}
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


def get_processed_commits(since_tag):
    git_cmd = ['git', 'log', f'{since_tag}..HEAD' if since_tag else 'HEAD', '--pretty=format:COMMIT:%H|%s', '--name-only']
    try:
        output = subprocess.check_output(git_cmd).decode('utf-8', errors='ignore').strip()
    except Exception:
        return {}

    processed_data = {"🚀 Features": [], "🐞 Bug Fixes": [], "🛠️ Refactors": [], "📦 Other Updates": []}
    raw_commits = re.split(r'\n?COMMIT:', output)

    for block in raw_commits:
        if not block.strip():
            continue
        lines = block.strip().split('\n')
        header = lines[0]
        files = [f for f in lines[1:] if f.strip()]
        msg = header.split('|', 1)[1]

        match = re.match(r'^(\w+)(\(.*\))?!?: (.*)$', msg)
        is_app_relevant = any(not is_noise(f) for f in files)

        if match:
            prefix, body = match.group(1).lower(), match.group(3)
            cat = MAPPINGS.get(prefix)
            if cat and (prefix in ['feat', 'fix'] or is_app_relevant):
                for part in re.split(r'[,;\n]', body):
                    part = part.strip()
                    if not part:
                        continue
                    lower_part = part.lower()
                    if any(kw in lower_part for kw in APP_KEYWORDS) or not any(kw in lower_part for kw in NOISE_KEYWORDS):
                        processed_data[cat].append(part)
        elif is_app_relevant:
            processed_data["📦 Other Updates"].append(msg)

    return processed_data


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
            {diff[:5000]}

            2. COMMIT MESSAGES (Developer intent):
            {commit_summary}
{first_release}
            STRICT RULES FOR CONTENT:
            - Use ONLY simple, non-technical language that a regular Stellaris player would understand.
            - NEVER mention code terms, function names, file names, or technical jargon (e.g., no 'refactored', 'struct', 'parser', 'serde').
            - Focus on the practical BENEFIT to the player (e.g., "You can now see X" or "Fixed wrong Y on the Z view").
            - Categories: 🚀 Features, 🐞 Bug Fixes, 🛠️ Improvements (Use 'Improvements' instead of 'Refactors' for users).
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
    commits_data = get_processed_commits(last_tag)
    commit_summary = ""
    for cat, items in commits_data.items():
        if items:
            commit_summary += f"{cat}:\n" + "\n".join([f"- {i}" for i in sorted(set(items))]) + "\n"

    # Fetch code diffs for AI analysis
    app_files = get_app_relevant_files()
    diff = get_git_diff(last_tag, app_files)

    # Attempt AI synthesis
    ai_body = generate_ai_notes(diff, commit_summary, api_key, "" if last_tag else readme_features())

    if ai_body and ("🚀" in ai_body or "###" in ai_body):
        print("[SUCCESS] Release notes synthesized by Gemini.")
        body = ai_body
    else:
        print("[INFO] Falling back to rule-based filtering logic.")
        body = ""
        for cat, items in commits_data.items():
            if items:
                body += f"### {cat}\n"
                for item in sorted(set(items)):
                    body += f"- {item}\n"
                body += "\n"

    now = datetime.datetime.now().strftime('%B %d, %Y')
    final_notes = f"## 📦 Release ({now})\n\n"
    if not body.strip():
        final_notes += "No major application changes in this release."
    else:
        final_notes += body

    return final_notes


if __name__ == "__main__":
    notes = generate_notes()
    with open("RELEASE_NOTES.md", "w", encoding="utf-8") as f:
        f.write(notes)
    print("[INFO] Final release notes written to RELEASE_NOTES.md")
