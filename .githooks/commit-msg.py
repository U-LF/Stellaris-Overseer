"""Adds a prefix to a plain commit message: "Add wire control" -> "feat: Add wire control".

Runs as git's commit-msg hook (see .githooks/commit-msg and CONTRIBUTING.md), so
you write commit messages as usual and the prefix is added when you commit,
from the command line or GitHub Desktop.

The first word decides: "Add ..." is feat, "Fix ..." is fix, "Refactor ..." is
refactor, "CI ..." is ci, and so on. When the first word says nothing, the files
in the commit decide: only docs is docs, only workflows is ci, only tests is
test, anything touching the app is feat. Messages that already have a prefix,
merges, reverts and fixup!/squash! commits are left alone. If anything goes
wrong the message is kept as it is: this hook never stops a commit.
"""

import re
import subprocess
import sys

# a prefix already there: "feat: ...", "fix(ui): ...", "feat!: ..."
PREFIXED = re.compile(r'^(feat|fix|docs|refactor|perf|chore|style|test|build|ci|revert)(\([^)]*\))?!?:\s', re.I)
# what git and the release workflow write themselves
LEAVE = re.compile(r'^(Merge |Revert "|fixup! |squash! |amend! )')

# first word -> prefix (an s, es or ed ending is ignored: "Adds", "Fixed")
FIRST_WORD = {}
for prefix, words in {
    'feat': 'add show support find introduce allow let enable new list include implement create provide',
    'fix': 'fix correct resolve prevent repair avoid',
    'perf': 'speed optimise optimize',
    'refactor': 'refactor clean simplify rename reorganise reorganize restructure tidy split extract move '
                'improve polish adjust tweak refine rework overhaul redesign revamp modify',
    'docs': 'doc docs document readme',
    'ci': 'ci cd workflow workflows',
    'test': 'test tests',
    'build': 'bump release version build',
    'chore': 'chore',
}.items():
    for w in words.split():
        FIRST_WORD[w] = prefix
# words anywhere in the message that mean a fix, when the first word doesn't say
FIX_WORDS = re.compile(r'\b(bugs?|crash(es|ed|ing)?|wrong|broken|errors?)\b', re.I)


def first_word(text):
    m = re.match(r'[A-Za-z]+', text)
    word = m.group(0).lower() if m else ''
    if word in FIRST_WORD:
        return word
    for end in ('es', 'ed', 's'):
        if word.endswith(end) and word[:-len(end)] in FIRST_WORD:
            return word[:-len(end)]
    return word


def staged_files():
    try:
        out = subprocess.check_output(['git', 'diff', '--cached', '--name-only'], stderr=subprocess.DEVNULL)
        return [f for f in out.decode('utf-8', errors='ignore').splitlines() if f.strip()]
    except Exception:
        return []


def from_files(files):
    """The prefix the files in the commit suggest."""
    def only(test):
        return files and all(test(f) for f in files)
    if only(lambda f: f.endswith('.md') or f.startswith('docs/') or f == 'LICENSE'):
        return 'docs'
    if only(lambda f: f.startswith('.github/')):
        return 'ci'
    if only(lambda f: f.startswith('tests/') or '/tests/' in f or f.endswith('.snap')):
        return 'test'
    if only(lambda f: f in ('Cargo.toml', 'Cargo.lock') or f.endswith('/Cargo.toml')):
        return 'build'
    if only(lambda f: f.startswith(('.githooks/', 'scripts/', '.claude/')) or f.startswith('.git')):
        return 'chore'
    return 'feat' if files else 'chore'


def prefix_for(subject, files):
    word = first_word(subject)
    if word in FIRST_WORD:
        return FIRST_WORD[word]
    if FIX_WORDS.search(subject):
        return 'fix'
    return from_files(files)


def main(path):
    with open(path, encoding='utf-8') as f:
        lines = f.read().split('\n')
    # the subject: the first line that isn't empty or one of git's # comments
    i = next((n for n, line in enumerate(lines) if line.strip() and not line.startswith('#')), None)
    if i is None:
        return
    subject = lines[i].strip()
    if PREFIXED.match(subject) or LEAVE.match(subject):
        return
    lines[i] = f"{prefix_for(subject, staged_files())}: {subject}"
    with open(path, 'w', encoding='utf-8', newline='') as f:
        f.write('\n'.join(lines))


if __name__ == '__main__':
    try:
        main(sys.argv[1])
    except Exception as e:  # never block a commit over a prefix
        print(f"commit-msg hook: left the message as it is ({e})", file=sys.stderr)
    sys.exit(0)
