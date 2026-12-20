"""Writes RELEASE_NOTES.md for the release workflow.

Collects what changed since the previous version tag: the commit messages
(subject and description), a list of every changed file, each code file's diff
and the notes of the last few releases (so nothing is announced twice). With a GEMINI_API_KEY it asks
Gemini to turn that into plain-language notes for players; without one, or if
every model fails, it lists the commit messages by kind instead.

Releases go to Gemini in one prompt with every diff whole, up to about
230,000 tokens, which a Flash model reads in seconds; tested against summaries
of parts, this gave the most accurate notes. Only a bigger release is split
into parts by area of the code: a Flash model reads each part in full and lists
what players would notice (marking pieces of a change that spans parts), and the
strongest model the key can use writes the notes from those lists, joining the
pieces. A file too big for one part is split between its hunks into neighbouring
parts, and a part that can't be summarised is sent as a shortened diff. Changes
to the README and the docs are left out: they also reword old features, which
then got announced as new.

Commits come in two styles and both are sorted: the project's own plain
sentences ("Add X", "Fix Y", "Make Z faster") by their first word, and
prefixed ones ("feat: add X", "fix: Y") by their prefix. Commits that only
touch CI, docs or tests are left out of the notes, but everyone outside the
project whose pull request is in the release is credited, whatever it changed
(this needs the gh CLI and GH_TOKEN; without them the notes are made the same
way, just without the credits).

Gemini models are read from the API, because Google renames and retires them
often. The notes are written by the strongest model the key can use: the
newest Gemini generation (Carbon, then Neon, then Hydrogen, as Google ranks
them), then the "pro" alias, then Flash newest first; the parts are summarised
by Flash, with Flash-Lite as a fallback (it missed changes when tested).
Limits are per model and per project and the API doesn't say how much is
left, so each error is read instead: a per-minute limit waits as long as the
error says and tries once more, a token limit sends less of the diff, a
used-up daily limit, a model without free quota or one too slow to answer is
skipped for the rest of the run, an overloaded model is tried once more unless
it took 30 seconds to say so, and a bad key stops trying. The whole attempt is capped in time, so a
release is never held up for long.

Run it by hand to preview the notes for the next release:
    python scripts/generate_release_notes.py --no-ai --prompt RELEASE_PROMPT.txt
(RELEASE_NOTES.md and RELEASE_PROMPT.txt are git-ignored.)
"""

import argparse
import datetime
import json
import os
import re
import subprocess
import sys
import time

# --- CONFIGURATION ---
NOISE_DIRS = ['.github/', '.githooks/', '.claude/', 'scripts/', 'docs/', 'tests/', 'target/', 'output/']
NOISE_PARTS = ['/tests/', '/examples/', '/benches/']
NOISE_FILES = ['README.md', 'CONTRIBUTING.md', 'ROADMAP.md', 'LICENSE', '.gitignore', '.gitattributes', 'Cargo.lock']
# changed files whose diff says nothing in words: listed with their size, never quoted
DATA_SUFFIXES = ('.json', '.lock', '.png', '.jpg', '.jpeg', '.gif', '.ico', '.svg', '.dds', '.ttf', '.woff',
                 '.woff2', '.sav', '.zip', '.exe')

FEATURES, FIXES, IMPROVEMENTS = "🚀 Features", "🐞 Bug Fixes", "🛠️ Improvements"
CATEGORIES = [FEATURES, FIXES, IMPROVEMENTS]
# words a heading may use for each category, as Gemini or a person might write it
HEADING_WORDS = {FEATURES: ('features', 'new features', 'new'),
                 FIXES: ('bug fixes', 'fixes', 'bugfixes', 'fixed'),
                 IMPROVEMENTS: ('improvements', 'improved', 'changes', 'enhancements')}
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
                'ui', 'view', 'accura', 'crash', 'speed', 'faster', 'map']
NOISE_KEYWORDS = ['ci', 'workflow', 'github', 'action', 'pipeline', 'devops', 'doc', 'readme', 'comment', 'manual',
                  'help', 'guide', 'wiki', 'build', 'package', 'dist', 'release', 'version', 'bump', 'test',
                  'screenshot', 'licen']
# commit description lines that are bookkeeping, not description
TRAILER = re.compile(r'^(co-authored-by|signed-off-by|reviewed-by|change-id|generated with)\b', re.I)

# What is sent to Gemini, in characters (code is about 2.8 to a token). The code diff gets the rest
# of PROMPT_BUDGET after the commits, earlier notes and file list; a token limit halves it. A release
# whose whole code diff doesn't fit is summarised in parts of up to BATCH_CHARS first.
PROMPT_BUDGET = 640_000
EARLIER_BUDGET = 8_000
STAT_BUDGET = 8_000
MIN_CODE_BUDGET = 8_000
BATCH_CHARS = 90_000
MAX_BATCHES = 10
SUMMARY_CHARS = 5_000

# Gemini
FLASH_ALIAS = 'gemini-flash-latest'
LITE_ALIAS = 'gemini-flash-lite-latest'
PRO_ALIAS = 'gemini-pro-latest'
# the newest generation's models by name, strongest first, as Google's model page describes them
KNOWN_RANK = ['carbon', 'neon', 'hydrogen']
NOT_TEXT = {'flash', 'pro', 'lite', 'live', 'tts', 'image', 'embedding', 'transcribe', 'translate', 'decision',
            'robotics', 'omni', 'audio'}
TOTAL_SECONDS = 900          # give up on Gemini after this long and use the commit list
BATCH_SHARE = 0.45           # the part of TOTAL_SECONDS the summaries may use
CALL_TIMEOUT_MS = 120_000    # one request; Google stops working on it after this long too
SLOW_BUSY = 30               # "overloaded" after this many seconds: the model is too busy to try again
MAX_WAIT = 65                # longest wait for a per-minute limit before moving on
TRIES_PER_MODEL = 2
NO_QUOTA, DAY_USED, GONE, SLOW, BUSY = ('this model has no free quota', "today's limit for this model is used up",
                                        'model not available', 'too slow to answer right now',
                                        'too busy right now')
SKIP_REASONS = {NO_QUOTA, DAY_USED, GONE, SLOW, BUSY}   # models left alone for the rest of the run


def git(*args, default=''):
    try:
        return subprocess.check_output(['git', *args], stderr=subprocess.DEVNULL).decode('utf-8', errors='ignore')
    except (OSError, subprocess.CalledProcessError):
        return default


def is_noise(path):
    """Files players never see: CI, docs, tests, examples, test snapshots and repository housekeeping."""
    return (any(path.startswith(d) for d in NOISE_DIRS) or path in NOISE_FILES
            or any(p in path for p in NOISE_PARTS) or path.endswith('.snap'))


def is_data(path):
    return path.lower().endswith(DATA_SUFFIXES)


# ------------------------------------------------------------------ which release

def last_tag(release_tag=None):
    """The previous release: the newest version tag before HEAD. A stable release skips
    pre-releases, so v1.3.0 is compared with v1.2.1, not with v1.3.0-beta."""
    stable = not (release_tag and '-' in release_tag)
    args = ['describe', '--tags', '--abbrev=0', '--match', 'v[0-9]*']
    if stable:
        args += ['--exclude', '*-*']
    return git(*args, 'HEAD^').strip() or None


def release_date():
    """Today, in the time zone of the commit being released (the maintainer's), so the date
    matches what they saw when they tagged it rather than the build machine's clock."""
    stamp = git('log', '-1', '--format=%cI', 'HEAD').strip()
    try:
        tz = datetime.datetime.fromisoformat(stamp.replace('Z', '+00:00')).tzinfo
    except ValueError:
        tz = datetime.timezone.utc
    return datetime.datetime.now(tz).strftime('%B %d, %Y').replace(' 0', ' ')


# ------------------------------------------------------------------ commits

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


def without_prefix(msg):
    """'ci: build a macOS download (#4)' -> 'Build a macOS download'."""
    m = re.match(r'^(\w+)(\(.*?\))?!?:\s*(.+)$', msg)
    return tidy(m.group(3) if m else msg)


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


def description(body):
    """A commit's own description, without trailers such as Co-Authored-By."""
    lines = [l.rstrip() for l in body.strip().splitlines()]
    return '\n'.join(l for l in lines if not TRAILER.match(l.strip())).strip()


def read_commits(since):
    """[{sha, subject, body, files, origin}] oldest first, merges left out. `origin` is how much of the
    code each commit changes players already had in the release `since` (see `origin`)."""
    shas = git('log', '--reverse', '--no-merges', '--format=%H', f'{since}..HEAD' if since else 'HEAD').split()
    commits = []
    for sha in shas:
        subject, _, body = git('show', '-s', '--format=%s%x00%b', sha).partition('\0')
        files = [f for f in git('show', '--name-only', '--format=', sha).splitlines() if f.strip()]
        commits.append({'sha': sha, 'subject': subject.strip(), 'body': description(body), 'files': files,
                        'origin': origin(since, sha)})
    return commits


# ------------------------------------------------------------------ what players already had
#
# A commit's message says what it changed since the commit before it, not since the last release: a
# "fix:" may repair something added two commits earlier that no player ever had. So each commit is
# checked line by line against the release: git blame, limited to the commits since the release,
# marks a line that was already in it as a "boundary" line.

HUNK = re.compile(r'^@@ -(\d+)(?:,(\d+))? \+\d+(?:,(\d+))? @@')


def touched_lines(parent, sha):
    """[(old path or None, new path, {old line numbers}, lines added)] for the files a commit changes.
    The old lines are the ones it removes or rewrites; a line inserted between two old ones counts
    the old line above it, the code it goes into."""
    out, cur = [], None
    for line in git('diff', '-U0', '--no-color', '--no-ext-diff', '-M', parent, sha).splitlines():
        if line.startswith('diff --git '):
            cur = [None, None, set(), 0]
            out.append(cur)
        elif cur is None:
            continue
        elif line.startswith('--- '):
            cur[0] = None if line[4:] == '/dev/null' else line[6:]
        elif line.startswith('+++ '):
            cur[1] = cur[0] if line[4:] == '/dev/null' else line[6:]
        elif line.startswith('@@'):
            m = HUNK.match(line)
            if not m:
                continue
            start, count = int(m.group(1)), 1 if m.group(2) is None else int(m.group(2))
            added = 1 if m.group(3) is None else int(m.group(3))
            cur[3] += added
            if count:
                cur[2].update(range(start, start + count))
            elif cur[0]:
                cur[2].add(max(start, 1))
    return [tuple(c) for c in out if c[1]]


def ranges(numbers):
    """[(first, last)] runs of consecutive numbers: {3, 4, 5, 9} -> [(3, 5), (9, 9)]."""
    runs = []
    for n in sorted(numbers):
        if runs and n == runs[-1][1] + 1:
            runs[-1][1] = n
        else:
            runs.append([n, n])
    return [tuple(r) for r in runs]


def from_release(since, parent, path, lines):
    """(lines that were in the release `since`, lines added after it) of these lines of `path` as
    they stand at `parent`. Ignores changes to spacing alone, so reformatted code keeps its age."""
    if not lines:
        return 0, 0
    args = ['blame', '-w', '-M', '--line-porcelain', f'{since}..{parent}']
    for a, b in ranges(lines):
        args += ['-L', f'{a},{b}']
    old = new = 0
    boundary = False
    for line in git(*args, '--', path).splitlines():
        if line.startswith('\t'):
            old, new = (old + 1, new) if boundary else (old, new + 1)
            boundary = False
        elif line == 'boundary':
            boundary = True
    return old, new


def origin(since, sha):
    """({path: lines players had in `since`}, {path: lines added after it}) for the app files a commit
    changes, or None for the first release, where everything is new. A file that wasn't in the release,
    under this name or another, counts every line it adds as new."""
    if not since:
        return None
    parent = git('rev-parse', '-q', '--verify', f'{sha}^').strip()
    if not parent:
        return None
    had, added = {}, {}
    for old, path, lines, count in touched_lines(parent, sha):
        if is_noise(path):
            continue
        if old:  # blame follows a file renamed since the release back to its released lines
            o, n = from_release(since, parent, old, lines)
            if not o and not git('rev-parse', '-q', '--verify', f'{since}:{old}').strip():
                n = max(n, count, len(lines))
        else:
            o, n = 0, max(count, len(lines))
        if o:
            had[path] = had.get(path, 0) + o
        if n:
            added[path] = added.get(path, 0) + n
    return had, added


def only_new(o):
    """Whether a commit changes only code that no release had yet."""
    return bool(o) and not o[0] and bool(o[1])


def origin_note(o, since):
    """What the notes' writer is told about a commit's code: whether players had it."""
    if not o or not (o[0] or o[1]):
        return ''
    if only_new(o):
        return (f"[All the code it changes was added after {since}: no player ever had what it fixes or "
                f"changes, so it is part of the new things in this release, not a bug fix]")

    def biggest(d):
        rows = sorted(d.items(), key=lambda kv: -kv[1])
        text = ', '.join(f"{p} ({n})" for p, n in rows[:6])
        return text + (f" and {len(rows) - 6} more files" if len(rows) > 6 else '')

    note = f"[Lines it changes that players had in {since}: {biggest(o[0])}"
    if o[1]:
        note += f". Lines added after {since}, which no player had: {biggest(o[1])}"
    return note + ']'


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


def sort_commits(commits, repo=None, lookup=pull_request_of):
    """({category: [text]}, {category: [(text, description)]}, credits).

    The first is the commit list the fallback notes are made of, the second the same with each
    commit's description and origin for Gemini. Credits name everyone outside the project whose pull request
    is in the release, including ones the notes leave out, such as a CI change."""
    processed = {cat: [] for cat in CATEGORIES}
    detailed = {cat: [] for cat in CATEGORIES}
    credits = []
    owner = repo.split('/')[0].lower() if repo else None
    for c in commits:
        pr = lookup(repo, c['sha'])
        if not pr:
            m = re.search(r'\(#(\d+)\)\s*$', c['subject'])
            pr = (int(m.group(1)), None) if m else None
        login = pr[1] if pr else None
        if pr and login and login.lower() != owner and not login.endswith('[bot]'):
            credits.append((login, f"{without_prefix(c['subject'])} (#{pr[0]})", pr[0]))
        found = classify(c['subject'], c['files'])
        if not found:
            continue
        cat, text = found
        if pr:
            text = f"{text} (#{pr[0]})"
        if text in processed[cat] or text in (t for t, *_ in detailed[cat]):
            continue
        # a fix of code no release had yet repaired nothing players saw: the new thing it belongs
        # to is listed already, so the plain list leaves it out; Gemini still reads it, told so
        if not (cat == FIXES and only_new(c.get('origin'))):
            processed[cat].append(text)
        detailed[cat].append((text, c['body'].strip(), c.get('origin')))
    return processed, detailed, credits


def credits_section(credits):
    """Thanks to everyone outside the project whose pull request is in this release."""
    if not credits:
        return ""
    seen, lines = set(), []
    for login, text, number in sorted(credits, key=lambda c: c[2]):
        if (login, number) in seen:
            continue
        seen.add((login, number))
        lines.append(f"- @{login}: {text}")
    return "### 🙌 Contributors\nThanks to everyone who sent a pull request for this release:\n" + "\n".join(lines) + "\n"


# ------------------------------------------------------------------ what changed in the code

EMPTY_TREE = '4b825dc642cb6eb9a060e54bf8d69288fbee4904'


def changed_files(since):
    """[(path, added, removed, binary)] for the app's files that changed since the tag."""
    out = git('diff', '--numstat', '-M', f'{since or EMPTY_TREE}..HEAD')
    files = []
    for line in out.splitlines():
        parts = line.split('\t')
        if len(parts) != 3:
            continue
        added, removed, path = parts
        if '=>' in path:  # a rename: "dir/{old => new}.rs" or "old => new"
            path = re.sub(r'\{[^{}]*=> ([^{}]*)\}', r'\1', path)
            path = path.split(' => ')[-1].replace('//', '/')
        if is_noise(path):
            continue
        binary = added == '-'
        files.append((path, 0 if binary else int(added), 0 if binary else int(removed), binary))
    return files


def file_list(files):
    """One line per changed file, biggest first: what Gemini sees of every file, even cut ones."""
    rows = sorted(files, key=lambda f: -(f[1] + f[2]))
    lines = [f"{p} ({'binary' if b else f'+{a} -{r}'}){' [data]' if is_data(p) and not b else ''}"
             for p, a, r, b in rows]
    kept, size = [], 0
    for line in lines:
        if size + len(line) + 1 > STAT_BUDGET:
            kept.append(f"[... {len(lines) - len(kept)} more files]")
            break
        kept.append(line)
        size += len(line) + 1
    return '\n'.join(kept)


def shorten(text, limit):
    """The text cut at a line end to at most `limit` characters, saying how much was left out."""
    if len(text) <= limit:
        return text
    cut = text[:max(limit - 40, 0)]
    cut = cut[:cut.rfind('\n') + 1] if '\n' in cut else cut
    return cut + f"[... {text.count(chr(10)) - cut.count(chr(10))} more lines]\n"


def fair_share(sections, budget):
    """Fit [(name, text)] into `budget` characters: small sections whole, the big ones sharing
    what's left equally. Returns the texts in the order given."""
    fitted, left = {}, budget
    order = sorted(range(len(sections)), key=lambda i: len(sections[i][1]))
    for n, i in enumerate(order):
        share = left // (len(order) - n)
        fitted[i] = shorten(sections[i][1], share)
        left -= len(fitted[i])
    return [fitted[i] for i in range(len(sections))]


def code_sections(since, files):
    """[(path, diff)] for every changed code file, whole."""
    sections = []
    for path, _, _, binary in files:
        if binary or is_data(path):
            continue
        d = git('diff', '-U2', '--no-color', f'{since or EMPTY_TREE}..HEAD', '--', path)
        if d.strip():
            sections.append((path, d))
    return sections


def area(path):
    """The part of the app a file belongs to: 'crates/map' for crates/map/src/threat.rs."""
    parts = path.split('/')
    return '/'.join(parts[:2]) if parts[0] == 'crates' and len(parts) > 2 else parts[0]


def split_diff(path, text, limit):
    """A file's diff in pieces of at most about `limit` characters, so a big file is read whole across
    neighbouring parts instead of being cut short. Pieces end between hunks (one change and the next);
    a hunk too big for one piece, such as a whole new file, ends at a blank line where it can. Every
    piece repeats the file's header and says which piece it is."""
    if len(text) <= limit:
        return [text]
    lines = text.splitlines(keepends=True)
    first = next((n for n, line in enumerate(lines) if line.startswith('@@')), len(lines))
    header = ''.join(lines[:first])
    hunks, cur = [], []
    for line in lines[first:]:
        if line.startswith('@@') and cur:
            hunks.append(''.join(cur))
            cur = []
        cur.append(line)
    if cur:
        hunks.append(''.join(cur))
    room = max(limit - len(header) - 200, 2000)
    pieces, cur = [], ''
    for hunk in hunks:
        if cur and len(cur) + len(hunk) > room:
            pieces.append(cur)
            cur = ''
        while len(cur) + len(hunk) > room:
            window = hunk[:room - len(cur)]
            blank = window.rfind('\n+\n')                  # a blank line in added code: cut after it
            if blank > len(window) * 0.6:
                end = blank + 3
            else:                                         # else after the last whole line
                end = window.rfind('\n') + 1 or len(window)
            pieces.append(cur + hunk[:end])
            cur, hunk = '', hunk[end:]
        cur += hunk
    if cur:
        pieces.append(cur)
    count = len(pieces)
    return [f"### {path}: piece {n} of {count} of this file's diff (the others are in the neighbouring parts)\n"
            + (header if not piece.startswith(header) else '') + piece for n, piece in enumerate(pieces, 1)]


def make_batches(sections, limit=BATCH_CHARS, most=MAX_BATCHES):
    """[(label, files, text)]: every diff whole, in path order so each part covers one area of the app
    as far as possible, packed into parts of about `limit` characters. A file bigger than that is split
    into pieces in neighbouring parts (see split_diff). With more than `most` parts the parts grow."""
    total = sum(len(t) for _, t in sections)
    limit = max(limit, -(-total // most))
    while True:
        batches, cur, size = [], [], 0
        for path, text in sorted(sections):
            for piece in split_diff(path, text, limit):
                if cur and size + len(piece) > limit:
                    batches.append(cur)
                    cur, size = [], 0
                cur.append((path, piece))
                size += len(piece)
        if cur:
            batches.append(cur)
        if len(batches) <= most:
            break
        limit = int(limit * 1.25)
    out = []
    for b in batches:
        files = list(dict.fromkeys(p for p, _ in b))
        areas = list(dict.fromkeys(area(p) for p in files))
        out.append((', '.join(areas), files, ''.join(t for _, t in b)))
    return out


def earlier_notes(since, count=3):
    """The published notes of the last `count` releases up to `since`, without their title and
    credits: what players were already told, so a change isn't announced twice. Needs the gh CLI;
    empty without it."""
    if not since:
        return ''
    tags = [t for t in git('tag', '--merged', since, '--sort=-v:refname', '--list', 'v[0-9]*').split()
            if '-' not in t or '-' in since][:count]
    out = []
    for tag in tags:
        try:
            body = subprocess.check_output(['gh', 'release', 'view', tag, '--json', 'body', '-q', '.body'],
                                           stderr=subprocess.DEVNULL, timeout=30).decode('utf-8', errors='ignore')
        except (OSError, subprocess.CalledProcessError, subprocess.TimeoutExpired):
            continue
        body = no_dashes(tidy_notes(body))
        if body:
            out.append(f"{tag}:\n{body.strip()}")
    return shorten('\n\n'.join(out), EARLIER_BUDGET)


def readme_features():
    """The README's feature list, used to describe the app in its first release."""
    try:
        text = open('README.md', encoding='utf-8').read()
        start = text.index('## Features')
        end = text.index('\n## ', start + 1)
        return text[start:end].strip()
    except (OSError, ValueError):
        return ""


# ------------------------------------------------------------------ the prompt

def commit_text(detailed, since=None):
    out = []
    for cat, items in detailed.items():
        if items:
            out.append(f"{cat}:")
            for text, body, *rest in items:
                out.append(f"- {text}")
                out.extend(f"    {l}" for l in body.splitlines() if l.strip())
                note = origin_note(rest[0] if rest else None, since)
                if note:
                    out.append(f"    {note}")
    return '\n'.join(out)


APP = """"Stellaris Overseer" is a free, read-only companion app for the game Stellaris. It reads the player's
saves and their installed game files and shows their empire on a local dashboard in the browser."""

RULES = """RULES:
- Use plain words a Stellaris player understands. Never mention code, file names, functions, crates, modules,
  tests, CI, builds or refactoring.
- Say what the player can now do or see, and for a fix what was wrong before.
- A bug fix is only something that was wrong in a release players already had. Under each commit, a line in
  [brackets] says which of the code it changes players had in the last release. A commit that changes only
  code added since then fixed something no player ever saw: never list it as a bug fix; the new thing it
  belongs to is described as it works now. When a commit changes both, only its changes to code players had
  can be bug fixes. Code in a file that is new since the last release ("new file mode" in its diff) is new,
  never a fix, and so is the way a new thing handles errors.
- Only list changes the material above shows. Don't invent anything, and don't pad with generic lines such as
  "performance improvements" or "minor bug fixes".
- Put related changes in one bullet. Start each bullet with a short bold name, then a colon and one or two
  sentences: "- **Galaxy map**: ...".
- Leave out changes players would never notice, and changes to documentation or setup instructions alone.
- Keep a pull request number such as (#2) at the end of the bullet it belongs to.
- Never use a dash between words or parts of a sentence: no em dash, no en dash, no spaced hyphen. Use a comma,
  a colon, brackets, "to" for a range, or a new sentence. Hyphenated words such as "front-line" are fine.
- Use exactly these headings, in this order, and only the ones with bullets under them:
  ### 🚀 Features
  ### 🐞 Bug Fixes
  ### 🛠️ Improvements
- Return only the headings and bullets: no title, intro, outro, contributors or thanks section, no code fences.
"""


class Material:
    """Everything the notes are written from. The code changes go in whole when they fit in one
    prompt; otherwise each file gets a fair share, or, once `summaries` is set, the parts' summaries
    stand in for them. A model's token limit makes the shortened diffs smaller (`shrink`)."""

    def __init__(self, since, detailed, first_release_features='', earlier=None):
        self.since = since
        self.commits = commit_text(detailed, since)
        self.earlier = earlier_notes(since) if earlier is None else earlier
        self.files = changed_files(since)
        self.file_list = file_list(self.files)
        self.features = first_release_features
        self.code_budget = max(PROMPT_BUDGET - len(self.commits) - len(self.earlier)
                               - len(self.file_list) - len(self.features) - 4000, MIN_CODE_BUDGET)
        self._code = None
        self._sections = None
        self.summaries = None   # [(label, summary or None, diff)] once the parts are summarised
        self._batches = None

    def sections(self):
        if self._sections is None:
            self._sections = code_sections(self.since, self.files)
        return self._sections

    def code_size(self):
        return sum(len(t) for _, t in self.sections())

    def fits(self):
        """Whether every code diff fits whole in one prompt."""
        return self.code_size() <= self.code_budget

    def batches(self):
        if self._batches is None:
            self._batches = make_batches(self.sections())
        return self._batches

    def part_map(self):
        """Which files each part holds, so every reader knows what the other parts cover."""
        return '\n'.join(f"Part {n}: {', '.join(files)}" for n, (_, files, _) in enumerate(self.batches(), 1))

    def code(self):
        if self._code is None:
            self._code = ''.join(fair_share(self.sections(), self.code_budget))
        return self._code

    def shrink(self):
        """Halve the code diff; False when it can't get smaller."""
        if self.code_budget <= MIN_CODE_BUDGET:
            return False
        self.code_budget = max(self.code_budget // 2, MIN_CODE_BUDGET)
        self._code = None
        return True

    def empty(self):
        return not (self.commits or self.files or self.features)

    def code_part(self):
        if self.summaries is None:
            note = 'whole' if self.fits() else 'shortened to fit; "[... N more lines]" marks a cut'
            return f"CODE CHANGES (each file's diff, {note}):\n{self.code() or '(none)'}"
        missing = [s for s in self.summaries if not s[1]]
        share = self.code_budget // max(len(missing), 1)
        out = ["WHAT CHANGED IN THE CODE (too big to send at once, so it was split into parts, each read in full "
               "and summarised. \"New\", \"Fix\" and \"Change\" lines say what players would notice. One change can "
               "span several parts: \"Partial\" lines are such pieces, so join them with the matching lines of the "
               "other parts into one bullet, and list a change seen in several parts only once.)",
               "", "FILES IN EACH PART:", self.part_map()]
        for i, (label, summary, diff) in enumerate(self.summaries, 1):
            out.append(f"\nPart {i} of {len(self.summaries)} ({label}):")
            out.append(summary if summary else
                       "(not summarised; its diff, shortened to fit, instead)\n" + shorten(diff, share))
        return '\n'.join(out)

    def prompt(self):
        first = ''
        if self.features:
            first = f"""
FIRST RELEASE: there is no earlier release, so this is the whole app. Describe what it offers, under
"### 🚀 Features" only, from this feature list in the README:
{self.features}
"""
        return f"""You write the release notes for {APP} Write the notes for players, not for developers.

COMMITS (grouped by kind; "(#2)" at the end is a pull request; indented lines are the commit's own description):
{self.commits or '(none)'}

EARLIER RELEASES (notes players already got: never announce these again; mention one only if this release
changes it, and then say what changed):
{self.earlier or '(none)'}

CHANGED FILES (every one, biggest change first; [data] files are tables the app reads):
{self.file_list or '(none)'}

{self.code_part()}
{first}
{RULES}"""

    def batch_prompt(self, number, count, label, diff):
        return f"""You help write the release notes for {APP}

The release's code changes are too big to read at once, so they are read in parts. This is part {number} of
{count} ({label}). The commit messages of the whole release and the files in every part are below for
context only: describe what THIS part's diff shows. A file too big for one part is split into pieces in
neighbouring parts; its header says which piece you have.

COMMITS:
{shorten(self.commits, 6000) or '(none)'}

FILES IN EACH PART:
{self.part_map()}

CODE CHANGES IN THIS PART (git diffs; "[... N more lines]" marks a cut):
{diff}

TASK: list what a player would notice from the changes in this part: new things they can see or do, fixes,
and changed behaviour.
- "- Fix:" is only for something that was wrong before this release: old lines ("-") replaced, or a check
  added to code that was already there. Code that is all new, a new file ("new file mode") or new lines that
  handle a new thing's errors, is "- New:", even when it reads like a fix.
- One line each, starting with "- New:", "- Fix:" or "- Change:".
- When this part only shows a piece of a change whose rest is in another part (say, code that draws a panel
  whose data comes from elsewhere, or the first piece of a split file), write "- Partial:" and say what this
  piece does and what it seems to belong to.
- Be concrete: name the view, panel, button, label or message the player sees, as the code writes it.
- Only what this diff shows; don't guess. Skip what players never notice (internal changes, tests, build).
- If nothing in this part is visible to players, reply with exactly: Nothing players would notice.
- At most 15 lines. No intro, no headings.
"""

    def preview(self):
        """Everything that would be sent to Gemini, for --prompt."""
        if self.fits():
            return self.prompt()
        parts = self.batches()
        out = [f"===== {len(parts)} PARTS, each summarised by a fast model first =====\n"]
        for i, (label, _, diff) in enumerate(parts, 1):
            out.append(f"===== PART {i} of {len(parts)}: {label} ({len(diff):,} characters) =====\n")
            out.append(self.batch_prompt(i, len(parts), label, diff))
        self.summaries = [(label, '- (summary from Gemini)', diff) for label, _, diff in parts]
        out.append("===== THE NOTES, written from the summaries =====\n")
        out.append(self.prompt())
        self.summaries = None
        return '\n'.join(out)


# ------------------------------------------------------------------ Gemini

def pick_models(client):
    """(writers, summarisers, error): the models to try, best first, for writing the notes and for
    summarising the parts of a big release. Read from the API because Google renames and retires
    models often. Writers: the newest Gemini generation (strongest first, see KNOWN_RANK), the "pro"
    alias, stable Flash newest first, the Flash alias, a Flash preview and lastly Flash-Lite. Models
    without free quota fail at once and are skipped, so a paid key gets the strongest model and a free
    key the strongest free one. Summarisers, for the parts of a release too big for one prompt: a Flash
    preview, stable Flash newest first, then Flash-Lite (cheaper, but it missed changes when tested).
    GEMINI_MODEL and GEMINI_BATCH_MODEL (one name or a comma-separated list) override them. `error` is
    the API error when even listing failed."""
    def env_list(name):
        return [m.strip() for m in os.getenv(name, "").split(',') if m.strip()]

    error = None
    try:
        names = [m.name.split('/')[-1] for m in client.models.list()
                 if 'generateContent' in (m.supported_actions or [])]
    except Exception as e:
        print(f"[WARNING] Could not list Gemini models ({str(e)[:200]}).")
        names, error = [], e

    def version(name):
        m = re.match(r'^gemini-(\d+)(?:\.(\d+))?-', name)
        return (int(m.group(1)), int(m.group(2) or 0)) if m else (0, 0)

    def newest(pattern):
        return sorted((n for n in names if re.fullmatch(pattern, n)), key=version, reverse=True)

    named = [n for n in names if (m := re.fullmatch(r'gemini-(\d+)-([a-z]+)', n)) and m.group(2) not in NOT_TEXT]
    top = max((version(n) for n in named), default=None)
    newest_gen = sorted((n for n in named if version(n) == top),
                        key=lambda n: (KNOWN_RANK.index(n.split('-')[-1]) if n.split('-')[-1] in KNOWN_RANK
                                       else len(KNOWN_RANK), n))
    flash = newest(r'gemini-\d+(\.\d+)?-flash')
    lite = newest(r'gemini-\d+(\.\d+)?-flash-lite')
    preview = newest(r'gemini-\d+(\.\d+)?-flash-preview(-[\w-]+)?')
    alias = lambda a: [a] if a in names else []
    writers = newest_gen + alias(PRO_ALIAS) + flash[:3] + alias(FLASH_ALIAS) + preview[:1] + (lite[:1] or alias(LITE_ALIAS))
    summarisers = preview[:1] + flash[:2] + lite[:2] + alias(LITE_ALIAS)
    writers = env_list('GEMINI_MODEL') or list(dict.fromkeys(writers)) or [FLASH_ALIAS]
    summarisers = env_list('GEMINI_BATCH_MODEL') or list(dict.fromkeys(summarisers)) or [LITE_ALIAS]
    return writers, summarisers, error


def error_parts(e):
    """(HTTP code, status, message, [quota violations], retry delay in seconds or None) of an API error."""
    code = getattr(e, 'code', None)
    status = (getattr(e, 'status', None) or '').upper()
    message = getattr(e, 'message', None) or str(e)
    details = getattr(e, 'details', None)
    violations, delay = [], None
    err = details.get('error', details) if isinstance(details, dict) else {}
    for d in (err.get('details') or []) if isinstance(err, dict) else []:
        if not isinstance(d, dict):
            continue
        kind = d.get('@type', '')
        if kind.endswith('QuotaFailure'):
            violations += [v for v in d.get('violations', []) if isinstance(v, dict)]
        elif kind.endswith('RetryInfo'):
            m = re.match(r'^\s*([\d.]+)\s*s', str(d.get('retryDelay', '')))
            delay = float(m.group(1)) if m else None
    if delay is None:
        m = re.search(r'retry in ([\d.]+)\s*s', message, re.I)
        delay = float(m.group(1)) if m else None
    return code, status, message, violations, delay


def judge(e, tries, waited=0):
    """What to do after a failed call: ('retry', wait), ('shrink', wait), ('next', 0) or ('stop', 0),
    with a short reason for the log. `tries` is how many calls this model has had and `waited` how
    long this one took. A model left with a reason in SKIP_REASONS isn't tried again in this run."""
    code, status, message, violations, delay = error_parts(e)
    text = message.lower()
    quota = ' '.join(f"{v.get('quotaId', '')} {v.get('quotaMetric', '')}" for v in violations).lower()
    if code == 429 or status == 'RESOURCE_EXHAUSTED':
        if any(str(v.get('quotaValue', '')).strip() == '0' for v in violations) or 'limit: 0' in text:
            return 'next', 0, NO_QUOTA
        if 'perday' in quota or 'per_day' in quota or 'daily' in text or 'per day' in text:
            return 'next', 0, DAY_USED
        wait = delay if delay is not None else 20 * tries
        if wait > MAX_WAIT:
            return 'next', 0, f'limited for {wait:.0f}s'
        if 'token' in quota or 'token' in text:
            return 'shrink', wait, 'too many input tokens a minute'
        return 'retry', wait, 'too many requests a minute'
    # a wrong key comes back as 400 INVALID_ARGUMENT with reason API_KEY_INVALID on the Gemini API
    bad_key = 'api_key_invalid' in str(getattr(e, 'details', '')).lower() or \
        ('api key' in text and ('not valid' in text or 'invalid' in text or 'expired' in text))
    if code in (401, 403) or status in ('UNAUTHENTICATED', 'PERMISSION_DENIED') or bad_key:
        return 'stop', 0, 'the API key was refused'
    if code == 404 or status == 'NOT_FOUND':
        return 'next', 0, GONE
    if code == 400 or status in ('INVALID_ARGUMENT', 'FAILED_PRECONDITION'):
        if 'token' in text and ('exceed' in text or 'too long' in text or 'limit' in text):
            return 'shrink', 0, 'prompt too long for this model'
        return 'next', 0, 'request refused'
    # Google stops a request at the client's timeout and answers 504; a model that slow now is left alone
    if code in (408, 504) or status == 'DEADLINE_EXCEEDED' or 'timeout' in type(e).__name__.lower():
        return 'next', 0, SLOW
    if code in (500, 502, 503, 529) or status in ('UNAVAILABLE', 'INTERNAL'):
        # a quick "overloaded" is worth one more try; one after a long wait means a queue: move on
        if waited >= SLOW_BUSY:
            return 'next', 0, BUSY
        return 'retry', delay if delay is not None else 10 * tries, 'overloaded'
    # no HTTP status: network trouble
    return 'retry', 5 * tries, 'no answer'


def heading_category(words):
    """Which of the three sections a heading's words mean: a category, 'drop' for a contributors
    or thanks section, or None for anything else (a title such as "Release notes")."""
    if re.search(r'contributor|thank|credit|acknowledg', words):
        return 'drop'
    if re.search(r'\bfix|\bbug', words):
        return FIXES
    if re.search(r'feature|\bnew\b|\badded\b', words):
        return FEATURES
    if re.search(r'improve|change|enhance|tweak|polish|update', words):
        return IMPROVEMENTS
    return None


def tidy_notes(text):
    """Gemini's notes rewritten into the three sections, each once, in a fixed order, with the
    headings written one way (### and the emoji). Code fences, titles and any contributors section
    are removed, and headings Gemini words its own way ("**Bug fixes:**", "## What's new") are
    sorted by their words. None when there is no bullet in it."""
    if not text:
        return None
    text = re.sub(r'^\s*```[\w-]*\s*\n|\n\s*```\s*$', '', text.strip())
    sections = {cat: [] for cat in CATEGORIES}
    loose = []
    current = loose
    for line in text.splitlines():
        stripped = line.strip()
        is_bullet = re.match(r'\s*[-*+]\s', line) is not None
        words = re.sub(r'^[^A-Za-z]+', '', re.sub(r'[#*_:\s]+$', '', re.sub(r'^[#\s*_]+', '', stripped))).lower()
        hashed = stripped.startswith('#')
        bold_line = re.fullmatch(r'(\*\*|__)[^*_]+(\*\*|__):?', stripped) is not None
        named = words in sum(HEADING_WORDS.values(), ())
        if not is_bullet and (hashed or ((bold_line or named) and len(words) < 40)):
            cat = heading_category(words)
            if cat == 'drop':
                current = None
                continue
            if cat:
                current = sections[cat]
                continue
            if hashed:
                # a title or a heading of its own: dropped, and it ends a contributors section
                current = loose if current is None else current
                continue
            # a bold line that names no section is ordinary text
        if current is None or not stripped:
            continue
        current.append(line.rstrip())
    parts = ['\n'.join(loose)] if loose else []
    parts += [f"### {cat}\n" + '\n'.join(lines) for cat, lines in sections.items() if lines]
    body = '\n\n'.join(parts).strip()
    if not re.search(r'^\s*[-*+]\s+\S', body, re.M):
        return None
    if loose:
        print("[WARNING] Some notes came without a heading; they are kept at the top.")
    return body + '\n'


DASH = '\u2014\u2013\u2012\u2015'   # em, en, figure and horizontal bar dashes


def no_dashes_line(line):
    """One line of notes without dashes between words: a bold name's dash becomes a colon, a number
    range "to", an unspaced en dash in a compound a hyphen, a pair of dashes around a list brackets,
    and any other dash (spaced hyphens and "--" too) a comma. A list marker at the start is kept."""
    m = re.match(r'(\s*[-*+]\s+)?(.*)$', line)
    lead, rest = m.group(1) or '', m.group(2)
    rest = re.sub(rf'^\s*[{DASH}]+\s*', '', rest)
    rest = re.sub(rf'(\*\*[^*]+\*\*|__[^_]+__)\s*(?:[{DASH}]|--|\s-)\s*', r'\1: ', rest)
    rest = re.sub(rf'(\d)\s*[{DASH}]\s*(\d)', r'\1 to \2', rest)
    rest = re.sub(r'(?<=[A-Za-z])\u2013(?=[A-Za-z])', '-', rest)
    # a list between two dashes would blur into the sentence as commas: "fight together (a, b and c) inside"
    rest = re.sub(rf'\s*[{DASH}]\s*([^{DASH}]*?,[^{DASH}]*?)\s*[{DASH}]\s*(?=\w)', r' (\1) ', rest)
    rest = re.sub(rf'\s*(?:[{DASH}]+|(?<=\S)--(?=\S)|\s--?\s)\s*', ', ', rest)
    rest = re.sub(r',\s*([,.;:!?)])', r'\1', rest)
    rest = re.sub(r'\(\s*,\s*', '(', rest)
    rest = re.sub(r'^\s*,\s*', '', rest)
    rest = re.sub(r'[ \t]{2,}', ' ', rest).rstrip(' ,')
    return lead + rest


def no_dashes(text):
    """Notes without the dashes models like to write between words, line by line."""
    if not text:
        return text
    return '\n'.join(no_dashes_line(line) for line in text.split('\n'))


def tidy_summary(text):
    """A part's summary, without code fences and capped in length; None when empty."""
    if not text or not text.strip():
        return None
    text = re.sub(r'^\s*```[\w-]*\s*\n|\n\s*```\s*$', '', text.strip())
    return shorten(text, SUMMARY_CHARS).strip() or None


class Gemini:
    """The calls to Gemini for one release: the clock, the models left alone, and what went wrong."""

    def __init__(self, client, sleep, clock):
        self.client, self.sleep, self.clock = client, sleep, clock
        self.start = clock()
        self.skip = set()
        self.log = []
        self.stopped = False

    def ask(self, models, make_prompt, accept, deadline, what, shrink=None):
        """The first answer `accept` turns into something, trying the models in order; None if none
        does before `deadline`. Sets `stopped` when the key was refused."""
        for model in models:
            if model in self.skip:
                continue
            tries = 0
            while tries < TRIES_PER_MODEL:
                if self.clock() > deadline:
                    self.log.append(f"{what}: out of time")
                    return None
                tries += 1
                prompt = make_prompt()
                print(f"[INFO] {what}: asking {model} (try {tries}, {len(prompt):,} characters)...")
                began = self.clock()
                try:
                    response = self.client.models.generate_content(model=model, contents=prompt)
                except Exception as e:
                    took = self.clock() - began
                    action, wait, why = judge(e, tries, took)
                    code = getattr(e, 'code', None) or type(e).__name__
                    print(f"[WARNING] {model}: {code} {why} after {took:.0f}s. {str(e)[:240]}")
                    self.log.append(f"{model}: {why}")
                    if action == 'stop':
                        print("[ERROR] Stopping: other models would be refused too.")
                        self.stopped = True
                        return None
                    if action == 'next':
                        if why in SKIP_REASONS:
                            self.skip.add(model)
                        break
                    if action == 'shrink' and not (shrink and shrink()):
                        break
                    if tries >= TRIES_PER_MODEL or self.clock() + wait > deadline:
                        break
                    if wait:
                        print(f"[INFO] Waiting {wait:.0f}s before trying {model} again.")
                        self.sleep(wait)
                    continue
                result = accept(getattr(response, 'text', None))
                # The API doesn't document any header for the quota left; log one if it ever sends it.
                headers = getattr(getattr(response, 'sdk_http_response', None), 'headers', None) or {}
                limits = {k: v for k, v in dict(headers).items() if 'ratelimit' in k.lower() or 'quota' in k.lower()}
                if limits:
                    print(f"[INFO] Limit headers from {model}: {limits}")
                if result:
                    usage = getattr(response, 'usage_metadata', None)
                    tokens = getattr(usage, 'prompt_token_count', None)
                    print(f"[SUCCESS] {what}: answered by {model} in {self.clock() - began:.0f}s"
                          + (f" from {tokens:,} prompt tokens." if tokens else "."))
                    return result
                print(f"[WARNING] {model} gave no usable answer.")
                self.log.append(f"{model}: no usable answer")
                break
        return None


def summarise_parts(material, gem, models, deadline):
    """Set material.summaries: each part of a big release's code changes, read in full by a fast model.
    Leaves them unset when no part could be summarised, so the notes use shortened diffs instead."""
    parts = material.batches()
    print(f"[INFO] The code changes ({material.code_size():,} characters) are too big for one prompt: "
          f"summarising them in {len(parts)} parts first with {', '.join(models)}.")
    results = []
    for number, (label, _, diff) in enumerate(parts, 1):
        summary = gem.ask(models, lambda: material.batch_prompt(number, len(parts), label, diff), tidy_summary,
                          deadline, f"Part {number}/{len(parts)} ({label})")
        if gem.stopped:
            return
        results.append((label, summary, diff))
    done = sum(1 for _, summary, _ in results if summary)
    if not done:
        print("[WARNING] No part could be summarised; the notes are written from shortened diffs.")
        return
    if done < len(results):
        print(f"[WARNING] {len(results) - done} of {len(results)} parts weren't summarised; "
              "their shortened diffs are sent instead.")
    material.summaries = results


def generate_ai_notes(material, api_key, client=None, sleep=time.sleep, clock=time.monotonic):
    """Release notes from Gemini, or None. `client`, `sleep` and `clock` are for tests."""
    if not api_key and client is None:
        print("[INFO] No GEMINI_API_KEY found. Skipping AI generation.")
        return None
    if material.empty():
        print("[INFO] No changes found to summarize. Skipping AI.")
        return None
    if client is None:
        try:
            from google import genai
            from google.genai import types
        except ImportError:
            print("[WARNING] google-genai is not installed. Skipping AI generation.")
            return None
        try:
            # v1beta serves every model, including the "-latest" aliases that the stable v1 API lacks.
            # The SDK makes one attempt per call by default; the retries here decide everything.
            client = genai.Client(api_key=api_key, http_options=types.HttpOptions(
                api_version='v1beta', timeout=CALL_TIMEOUT_MS))
        except Exception as e:
            print(f"[ERROR] Could not start the Gemini client: {e}")
            return None

    gem = Gemini(client, sleep, clock)
    writers, summarisers, list_error = pick_models(client)
    if list_error is not None and judge(list_error, 1)[0] == 'stop':
        print("[ERROR] The API key was refused while listing models. Skipping AI generation.")
        return None
    print(f"[INFO] Models to write the notes: {', '.join(writers)}")
    if not material.fits():
        summarise_parts(material, gem, summarisers, gem.start + TOTAL_SECONDS * BATCH_SHARE)
        if gem.stopped:
            return None
    notes = gem.ask(writers, material.prompt, tidy_notes, gem.start + TOTAL_SECONDS, 'Notes', shrink=material.shrink)
    if notes:
        print(f"[INFO] Gemini took {clock() - gem.start:.0f}s in all.")
        return notes
    print(f"[ERROR] No Gemini model produced release notes. Tried: {'; '.join(gem.log) or 'nothing'}")
    return None


# ------------------------------------------------------------------ putting it together

def fallback_notes(processed):
    body = ""
    for cat, items in processed.items():
        if items:
            body += f"### {cat}\n" + "".join(f"- {item}\n" for item in items) + "\n"
    return body


def generate_notes(since=None, release_tag=None, api_key=None, repo=None, client=None, use_ai=True):
    since = since or last_tag(release_tag)
    print(f"[INFO] Analyzing repository state since: {since if since else 'beginning'}")
    commits = read_commits(since)
    processed, detailed, credits = sort_commits(commits, repo)
    material = Material(since, detailed, '' if since else readme_features())
    size = material.code_size()
    how = 'fits in one prompt' if material.fits() else f'{len(material.batches())} parts to summarise first'
    print(f"[INFO] {len(commits)} commits, {len(material.files)} changed app files, "
          f"{size:,} characters of code changes ({how}).")

    ai_body = generate_ai_notes(material, api_key, client) if use_ai else None
    if ai_body:
        body = ai_body
    else:
        print("[INFO] Falling back to rule-based filtering logic.")
        body = fallback_notes(processed)
    body = no_dashes(body)

    notes = f"## 📦 Release ({release_date()})\n\n"
    notes += (body.rstrip() + "\n") if body.strip() else "No major application changes in this release.\n"
    if credits:
        notes += "\n" + credits_section(credits)
    return notes


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.split('\n\n')[0])
    ap.add_argument('--since', help='previous release tag (default: the newest version tag before HEAD)')
    ap.add_argument('--out', default='RELEASE_NOTES.md', help='file to write (default RELEASE_NOTES.md)')
    ap.add_argument('--no-ai', action='store_true', help="don't ask Gemini; list the commits")
    ap.add_argument('--prompt', metavar='FILE', help='also write what would be sent to Gemini to FILE')
    args = ap.parse_args(argv)
    if hasattr(sys.stdout, 'reconfigure'):
        sys.stdout.reconfigure(encoding='utf-8')

    repo = github_repo()
    if args.prompt:
        since = args.since or last_tag(os.getenv('RELEASE_TAG'))
        _, detailed, _ = sort_commits(read_commits(since), repo, lookup=lambda r, s: None)
        with open(args.prompt, 'w', encoding='utf-8') as f:
            f.write(Material(since, detailed, '' if since else readme_features()).preview())
    notes = generate_notes(args.since, os.getenv('RELEASE_TAG'), os.getenv('GEMINI_API_KEY'), repo,
                           use_ai=not args.no_ai)
    with open(args.out, 'w', encoding='utf-8') as f:
        f.write(notes)
    print(f"[INFO] Final release notes written to {args.out}")


if __name__ == "__main__":
    main()
