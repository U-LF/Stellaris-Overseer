"""Tests for generate_release_notes.py: model order, what each Gemini error leads to, the tidying of
Gemini's notes, contributor credits and the fair sharing of the diff. No network and no API key needed:
Gemini is a stand-in that answers each call from a script.

    python -m unittest scripts/test_release_notes.py
"""

import os
import shutil
import subprocess
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import generate_release_notes as g  # noqa: E402

try:  # the SDK's own error classes, so the tests read errors exactly as they arrive
    from google.genai import errors as sdk_errors

    def api_error(code, body):
        cls = sdk_errors.ClientError if 400 <= code < 500 else sdk_errors.ServerError
        return cls(code, body)
except ImportError:  # same attributes as the SDK's APIError
    class _APIError(Exception):
        def __init__(self, code, body):
            err = body.get('error', {})
            self.code, self.details = code, body
            self.status, self.message = err.get('status'), err.get('message')
            super().__init__(f'{code} {self.status}. {body}')

    def api_error(code, body):
        return _APIError(code, body)


def quota_error(quota_id, value='15', delay=None, message='You exceeded your current quota.'):
    details = [{'@type': 'type.googleapis.com/google.rpc.QuotaFailure',
                'violations': [{'quotaMetric': 'generativelanguage.googleapis.com/generate_content_free_tier_requests',
                                'quotaId': quota_id, 'quotaDimensions': {'model': 'm', 'location': 'global'},
                                'quotaValue': value}]}]
    if delay is not None:
        details.append({'@type': 'type.googleapis.com/google.rpc.RetryInfo', 'retryDelay': f'{delay}s'})
    return api_error(429, {'error': {'code': 429, 'status': 'RESOURCE_EXHAUSTED', 'message': message,
                                     'details': details}})


def plain_error(code, status, message='error'):
    return api_error(code, {'error': {'code': code, 'status': status, 'message': message}})


NOTES = "### 🚀 Features\n- **Galaxy map**: see the whole galaxy.\n"


class Answer:
    def __init__(self, text):
        self.text = text
        self.usage_metadata = None


class Model:
    def __init__(self, name, actions=('generateContent',)):
        self.name = 'models/' + name
        self.supported_actions = list(actions)


class FakeModels:
    def __init__(self, names, script, list_error=None):
        self.names, self.script, self.list_error = names, script, list_error
        self.calls, self.prompts = [], []
        self.clock = None

    def list(self):
        if self.list_error:
            raise self.list_error
        return [n if isinstance(n, Model) else Model(n) for n in self.names]

    def generate_content(self, model, contents):
        self.calls.append(model)
        self.prompts.append(contents)
        if self.clock is not None:
            self.clock.now += getattr(self, 'cost', {}).get(model, 0)
        outcome = self.script.get(model, [Answer(NOTES)])
        item = outcome.pop(0) if len(outcome) > 1 else outcome[0]
        if isinstance(item, Exception):
            raise item
        return item


class FakeClient:
    def __init__(self, names, script=None, list_error=None):
        self.models = FakeModels(names, script or {}, list_error)


class FakeMaterial:
    def __init__(self):
        self.budget, self.shrinks = 100_000, 0

    def prompt(self):
        return 'x' * self.budget

    def shrink(self):
        if self.budget <= 8_000:
            return False
        self.budget //= 2
        self.shrinks += 1
        return True

    def empty(self):
        return False

    def fits(self):
        return True


class Clock:
    def __init__(self):
        self.now, self.slept = 0.0, []

    def __call__(self):
        return self.now

    def sleep(self, s):
        self.slept.append(s)
        self.now += s


def run(client, material=None):
    clock = Clock()
    client.models.clock = clock
    notes = g.generate_ai_notes(material or FakeMaterial(), 'key', client, sleep=clock.sleep, clock=clock)
    return notes, clock


MODELS = ['gemini-3.8-flash', 'gemini-3.6-flash', 'gemini-flash-latest']


def only(*names):
    """Pin the writers, as GEMINI_MODEL would."""
    os.environ['GEMINI_MODEL'] = ','.join(names)


# the text models a free key listed in December 2026 (plus ones that must be left out)
LISTED = ['gemini-3.6-flash', 'gemini-flash-latest', 'gemini-3.1-flash-lite', 'gemini-3.8-flash',
          'gemini-3-flash-preview', 'gemini-3.5-flash-lite', 'gemini-3.7-flash', 'gemini-2.5-flash',
          'gemini-3.5-flash', 'gemini-2.5-flash-lite', 'gemini-flash-lite-latest', 'gemini-3.1-flash-lite-preview',
          'gemini-2.5-pro', 'gemini-3.1-pro-preview', 'gemini-pro-latest', 'gemini-4-hydrogen', 'gemini-4-neon',
          'gemini-4-argon', 'gemini-4-carbon', 'gemma-4-31b-it', 'gemini-3.8-flash-tts', 'gemini-2.5-flash-image',
          'gemini-3.8-flash-lite-tts', Model('gemini-4-live', ['bidiGenerateContent']),
          Model('gemini-embedding-2', ['embedContent'])]


class ModelOrder(unittest.TestCase):
    def test_order(self):
        writers, summarisers, err = g.pick_models(FakeClient(LISTED))
        self.assertIsNone(err)
        self.assertEqual(writers, ['gemini-4-carbon', 'gemini-4-neon', 'gemini-4-hydrogen', 'gemini-4-argon',
                                   'gemini-pro-latest', 'gemini-3.8-flash', 'gemini-3.7-flash', 'gemini-3.6-flash',
                                   'gemini-flash-latest', 'gemini-3-flash-preview', 'gemini-3.5-flash-lite'])
        self.assertEqual(summarisers, ['gemini-3-flash-preview', 'gemini-3.8-flash', 'gemini-3.7-flash',
                                       'gemini-3.5-flash-lite', 'gemini-3.1-flash-lite', 'gemini-flash-lite-latest'])

    def test_older_list(self):
        writers, summarisers, _ = g.pick_models(FakeClient(['gemini-3.6-flash', 'gemini-flash-latest']))
        self.assertEqual(writers, ['gemini-3.6-flash', 'gemini-flash-latest'])
        self.assertEqual(summarisers, ['gemini-3.6-flash'])

    def test_listing_fails(self):
        writers, summarisers, err = g.pick_models(FakeClient([], list_error=plain_error(500, 'INTERNAL')))
        self.assertEqual((writers, summarisers), (['gemini-flash-latest'], ['gemini-flash-lite-latest']))
        self.assertIsNotNone(err)

    def test_override(self):
        os.environ['GEMINI_MODEL'], os.environ['GEMINI_BATCH_MODEL'] = 'a, b', 'c'
        try:
            self.assertEqual(g.pick_models(FakeClient(LISTED))[:2], (['a', 'b'], ['c']))
        finally:
            del os.environ['GEMINI_MODEL'], os.environ['GEMINI_BATCH_MODEL']


class Switching(unittest.TestCase):
    def setUp(self):
        only(*MODELS)

    def tearDown(self):
        os.environ.pop('GEMINI_MODEL', None)

    def test_overloaded_then_fine(self):
        c = FakeClient(MODELS, {'gemini-3.8-flash': [plain_error(503, 'UNAVAILABLE'), Answer(NOTES)]})
        notes, clock = run(c)
        self.assertEqual(notes, NOTES)
        self.assertEqual(c.models.calls, ['gemini-3.8-flash'] * 2)
        self.assertEqual(clock.slept, [10])

    def test_overloaded_moves_on_without_a_last_wait(self):
        c = FakeClient(MODELS, {'gemini-3.8-flash': [plain_error(503, 'UNAVAILABLE')]})
        notes, clock = run(c)
        self.assertEqual(notes, NOTES)
        self.assertEqual(c.models.calls, ['gemini-3.8-flash'] * 2 + ['gemini-3.6-flash'])
        self.assertEqual(clock.slept, [10])

    def test_overloaded_after_a_long_wait_moves_on(self):
        c = FakeClient(MODELS, {'gemini-3.8-flash': [plain_error(503, 'UNAVAILABLE')]})
        c.models.cost = {'gemini-3.8-flash': 155}
        notes, clock = run(c)
        self.assertEqual(notes, NOTES)
        self.assertEqual(c.models.calls, ['gemini-3.8-flash', 'gemini-3.6-flash'])
        self.assertEqual(clock.slept, [])

    def test_too_slow_moves_on_at_once(self):
        c = FakeClient(MODELS, {'gemini-3.8-flash': [plain_error(504, 'DEADLINE_EXCEEDED', 'Deadline expired')]})
        notes, clock = run(c)
        self.assertEqual(notes, NOTES)
        self.assertEqual(c.models.calls, ['gemini-3.8-flash', 'gemini-3.6-flash'])
        self.assertEqual(clock.slept, [])

    def test_client_timeout_moves_on_at_once(self):
        class ReadTimeout(Exception):
            pass
        c = FakeClient(MODELS, {'gemini-3.8-flash': [ReadTimeout('timed out')]})
        notes, clock = run(c)
        self.assertEqual(c.models.calls, ['gemini-3.8-flash', 'gemini-3.6-flash'])

    def test_daily_limit_moves_on_at_once(self):
        c = FakeClient(MODELS, {'gemini-3.8-flash': [quota_error('GenerateRequestsPerDayPerProjectPerModel-FreeTier', delay=40)]})
        notes, clock = run(c)
        self.assertEqual(notes, NOTES)
        self.assertEqual(c.models.calls, ['gemini-3.8-flash', 'gemini-3.6-flash'])
        self.assertEqual(clock.slept, [])

    def test_no_free_quota_moves_on_at_once(self):
        c = FakeClient(MODELS, {'gemini-3.8-flash': [quota_error('GenerateRequestsPerMinutePerProjectPerModel-FreeTier', value='0')]})
        notes, clock = run(c)
        self.assertEqual(c.models.calls, ['gemini-3.8-flash', 'gemini-3.6-flash'])
        self.assertEqual(clock.slept, [])

    def test_per_minute_limit_waits_as_told(self):
        c = FakeClient(MODELS, {'gemini-3.8-flash': [quota_error('GenerateRequestsPerMinutePerProjectPerModel-FreeTier', delay=37), Answer(NOTES)]})
        notes, clock = run(c)
        self.assertEqual(notes, NOTES)
        self.assertEqual(c.models.calls, ['gemini-3.8-flash'] * 2)
        self.assertEqual(clock.slept, [37])

    def test_long_wait_moves_on(self):
        c = FakeClient(MODELS, {'gemini-3.8-flash': [quota_error('GenerateRequestsPerMinutePerProjectPerModel-FreeTier', delay=300)]})
        notes, clock = run(c)
        self.assertEqual(c.models.calls, ['gemini-3.8-flash', 'gemini-3.6-flash'])
        self.assertEqual(clock.slept, [])

    def test_token_limit_sends_less(self):
        m = FakeMaterial()
        c = FakeClient(MODELS, {'gemini-3.8-flash': [
            quota_error('GenerateContentInputTokensPerModelPerMinute-FreeTier', delay=12), Answer(NOTES)]})
        notes, clock = run(c, m)
        self.assertEqual(notes, NOTES)
        self.assertEqual(m.shrinks, 1)
        self.assertEqual(clock.slept, [12])

    def test_429_without_details_waits_then_moves_on(self):
        c = FakeClient(MODELS, {'gemini-3.8-flash': [plain_error(429, 'RESOURCE_EXHAUSTED', 'Resource exhausted')]})
        notes, clock = run(c)
        self.assertEqual(c.models.calls, ['gemini-3.8-flash'] * 2 + ['gemini-3.6-flash'])
        self.assertEqual(clock.slept, [20])

    def test_bad_key_stops(self):
        c = FakeClient(MODELS, {'gemini-3.8-flash': [plain_error(403, 'PERMISSION_DENIED')]})
        notes, clock = run(c)
        self.assertIsNone(notes)
        self.assertEqual(c.models.calls, ['gemini-3.8-flash'])

    def test_bad_key_while_listing_stops(self):
        # a wrong key comes back as 400 on the Gemini API, a missing permission as 401 or 403
        for err in (plain_error(400, 'INVALID_ARGUMENT', 'API key not valid. Please pass a valid API key.'),
                    plain_error(401, 'UNAUTHENTICATED'), plain_error(403, 'PERMISSION_DENIED')):
            c = FakeClient(MODELS, list_error=err)
            notes, _ = run(c)
            self.assertIsNone(notes)
            self.assertEqual(c.models.calls, [])

    def test_other_bad_request_moves_on(self):
        c = FakeClient(MODELS, {'gemini-3.8-flash': [plain_error(400, 'INVALID_ARGUMENT', 'Unsupported option')]})
        notes, clock = run(c)
        self.assertEqual(notes, NOTES)
        self.assertEqual(c.models.calls, ['gemini-3.8-flash', 'gemini-3.6-flash'])

    def test_missing_model_moves_on(self):
        c = FakeClient(MODELS, {'gemini-3.8-flash': [plain_error(404, 'NOT_FOUND')]})
        notes, clock = run(c)
        self.assertEqual(c.models.calls, ['gemini-3.8-flash', 'gemini-3.6-flash'])

    def test_empty_answer_moves_on(self):
        c = FakeClient(MODELS, {'gemini-3.8-flash': [Answer('')], 'gemini-3.6-flash': [Answer('Nothing to report.')]})
        notes, _ = run(c)
        self.assertEqual(notes, NOTES)
        self.assertEqual(c.models.calls, MODELS)

    def test_gives_up_in_time(self):
        names = ['m%d' % i for i in range(40)]
        c = FakeClient(names, {n: [plain_error(503, 'UNAVAILABLE')] for n in names})
        only(*names)
        notes, clock = run(c)
        self.assertIsNone(notes)
        self.assertLessEqual(clock.now, g.TOTAL_SECONDS)

    def test_network_error_retries(self):
        c = FakeClient(MODELS, {'gemini-3.8-flash': [ConnectionError('connection reset'), Answer(NOTES)]})
        notes, clock = run(c)
        self.assertEqual(notes, NOTES)
        self.assertEqual(clock.slept, [5])


def file_diff(path, hunks, size):
    """A made-up diff of `path` with `hunks` hunks of about `size` characters each."""
    out = [f"diff --git a/{path} b/{path}\n--- a/{path}\n+++ b/{path}\n"]
    for h in range(hunks):
        out.append(f"@@ -{h * 100},5 +{h * 100},6 @@ fn f{h}()\n")
        out.extend(f"+    let {path.replace('/', '_').replace('.', '_')}_{h}_{n} = {n};\n" for n in range(size // 40))
    return ''.join(out)


def material_of(sections, budget=50_000):
    """A Material made from these diffs instead of git."""
    m = g.Material.__new__(g.Material)
    m.since, m.commits, m.earlier, m.features = 'v0', 'Features:\n- Add the galaxy map', 'v0:\n- **Old**: x', ''
    m.files = [(p, 1, 1, False) for p, _ in sections]
    m.file_list = '\n'.join(p for p, _ in sections)
    m.code_budget, m._code, m._sections, m.summaries, m._batches = budget, None, list(sections), None, None
    return m


class Batching(unittest.TestCase):
    def test_split_between_hunks(self):
        text = file_diff('crates/map/src/a.rs', 10, 5_000)
        pieces = g.split_diff('crates/map/src/a.rs', text, 12_000)
        self.assertGreater(len(pieces), 3)
        for n, piece in enumerate(pieces, 1):
            self.assertTrue(piece.startswith(f"### crates/map/src/a.rs: piece {n} of {len(pieces)}"))
            self.assertIn('+++ b/crates/map/src/a.rs', piece)
            body = piece.split('+++ b/crates/map/src/a.rs\n', 1)[1]
            self.assertTrue(body.startswith('@@'), body[:40])       # pieces start at a hunk
        added = [l for l in text.splitlines() if l.startswith('+ ')]
        joined = ''.join(pieces)
        self.assertTrue(all(l in joined for l in added))

    def test_one_huge_hunk_is_cut_at_lines(self):
        text = file_diff('crates/webui/assets/map.js', 1, 50_000)
        pieces = g.split_diff('crates/webui/assets/map.js', text, 12_000)
        self.assertGreater(len(pieces), 3)
        self.assertTrue(all(p.endswith('\n') for p in pieces))
        self.assertEqual(sum(l.startswith('+    let') for p in pieces for l in p.splitlines()),
                         sum(l.startswith('+    let') for l in text.splitlines()))

    def test_huge_hunk_is_cut_after_a_blank_line(self):
        body = ''.join(f'+    let x{n} = {n};\n' + ('+\n' if n % 40 == 39 else '') for n in range(3000))
        text = ('diff --git a/crates/map/src/a.rs b/crates/map/src/a.rs\n--- /dev/null\n+++ b/crates/map/src/a.rs\n'
                f'@@ -0,0 +1,3075 @@\n{body}')
        pieces = g.split_diff('crates/map/src/a.rs', text, 12_000)
        self.assertGreater(len(pieces), 3)
        for p in pieces[:-1]:
            self.assertTrue(p.endswith('\n+\n'), repr(p[-30:]))
        lines = [l for p in pieces for l in p.splitlines()[1:] if l.startswith('+    let')]
        self.assertEqual(lines, [l for l in text.splitlines() if l.startswith('+    let')])

    def test_parts_keep_areas_together_and_lose_nothing(self):
        sections = [('crates/map/src/threat.rs', file_diff('crates/map/src/threat.rs', 8, 20_000)),
                    ('crates/map/src/lib.rs', file_diff('crates/map/src/lib.rs', 2, 5_000)),
                    ('crates/webui/assets/map.js', file_diff('crates/webui/assets/map.js', 1, 120_000)),
                    ('Cargo.toml', file_diff('Cargo.toml', 1, 400))]
        parts = g.make_batches(sections)
        self.assertTrue(all(len(t) < g.BATCH_CHARS * 1.1 for _, _, t in parts), [len(t) for _, _, t in parts])
        joined = ''.join(t for _, _, t in parts)
        for _, text in sections:
            self.assertTrue(all(l in joined for l in text.splitlines() if l.startswith('+ ')))
        holders = [n for n, (_, files, _) in enumerate(parts) if 'crates/webui/assets/map.js' in files]
        self.assertEqual(holders, list(range(holders[0], holders[0] + len(holders))))   # neighbouring parts
        self.assertEqual(parts[0][0], 'Cargo.toml, crates/map')

    def test_many_parts_grow_instead(self):
        sections = [(f'crates/c{n}/src/lib.rs', file_diff(f'crates/c{n}/src/lib.rs', 1, 60_000)) for n in range(30)]
        self.assertLessEqual(len(g.make_batches(sections)), g.MAX_BATCHES)

    def big_release(self):
        sections = [(f'crates/c{n}/src/lib.rs', file_diff(f'crates/c{n}/src/lib.rs', 4, 20_000)) for n in range(3)]
        return material_of(sections)

    def test_parts_then_notes(self):
        m = self.big_release()
        self.assertFalse(m.fits())
        self.assertEqual(len(m.batches()), 3)
        os.environ['GEMINI_MODEL'], os.environ['GEMINI_BATCH_MODEL'] = 'writer', 'lite-a,lite-b'
        try:
            c = FakeClient([], {
                'lite-a': [quota_error('GenerateRequestsPerDayPerProjectPerModel-FreeTier')],
                'lite-b': [Answer('- New: part one'), plain_error(503, 'UNAVAILABLE'), plain_error(503, 'UNAVAILABLE'),
                           Answer('- Partial: part three')]})
            notes, clock = run(c, m)
        finally:
            del os.environ['GEMINI_MODEL'], os.environ['GEMINI_BATCH_MODEL']
        self.assertEqual(notes, NOTES)
        # lite-a has no quota left today, so it is asked once and then left alone
        self.assertEqual(c.models.calls, ['lite-a', 'lite-b', 'lite-b', 'lite-b', 'lite-b', 'writer'])
        self.assertIn('FILES IN EACH PART:\nPart 1: crates/c0/src/lib.rs', c.models.prompts[1])
        self.assertIn('This is part 1 of\n3', c.models.prompts[1])
        last = c.models.prompts[-1]
        self.assertIn('Part 1 of 3 (crates/c0):\n- New: part one', last)
        self.assertIn('Part 2 of 3 (crates/c1):\n(not summarised', last)
        self.assertIn('crates_c1_src_lib_rs_0_0', last)          # part 2's own diff stands in for it
        self.assertIn('Part 3 of 3 (crates/c2):\n- Partial: part three', last)
        self.assertNotIn('crates_c0_src_lib_rs_0_0', last)       # summarised parts aren't sent again

    def test_nothing_summarised_sends_shortened_diffs(self):
        m = self.big_release()
        os.environ['GEMINI_MODEL'], os.environ['GEMINI_BATCH_MODEL'] = 'writer', 'lite'
        try:
            c = FakeClient([], {'lite': [plain_error(404, 'NOT_FOUND')]})
            notes, _ = run(c, m)
        finally:
            del os.environ['GEMINI_MODEL'], os.environ['GEMINI_BATCH_MODEL']
        self.assertEqual(notes, NOTES)
        self.assertEqual(c.models.calls, ['lite', 'writer'])
        self.assertIn('CODE CHANGES (each file\'s diff, shortened to fit', c.models.prompts[-1])

    def test_refused_key_while_summarising_stops(self):
        m = self.big_release()
        os.environ['GEMINI_MODEL'], os.environ['GEMINI_BATCH_MODEL'] = 'writer', 'lite'
        try:
            c = FakeClient([], {'lite': [plain_error(403, 'PERMISSION_DENIED')]})
            notes, _ = run(c, m)
        finally:
            del os.environ['GEMINI_MODEL'], os.environ['GEMINI_BATCH_MODEL']
        self.assertIsNone(notes)
        self.assertEqual(c.models.calls, ['lite'])

    def test_small_release_is_sent_whole_in_one_prompt(self):
        m = material_of([('crates/a/src/lib.rs', file_diff('crates/a/src/lib.rs', 2, 3_000))])
        os.environ['GEMINI_MODEL'], os.environ['GEMINI_BATCH_MODEL'] = 'writer', 'lite'
        try:
            c = FakeClient([])
            notes, _ = run(c, m)
        finally:
            del os.environ['GEMINI_MODEL'], os.environ['GEMINI_BATCH_MODEL']
        self.assertEqual(c.models.calls, ['writer'])
        self.assertIn("CODE CHANGES (each file's diff, whole):", c.models.prompts[0])
        self.assertIn("EARLIER RELEASES (notes players already got", c.models.prompts[0])
        self.assertNotIn('README', c.models.prompts[0])

    def test_the_map_release_size_fits_one_prompt(self):
        # the galaxy map release: about 470,000 characters of code changes, sent whole in one prompt
        sections = [(f'crates/c{n}/src/lib.rs', file_diff(f'crates/c{n}/src/lib.rs', 4, 29_500)) for n in range(4)]
        m = material_of(sections, budget=g.PROMPT_BUDGET - 20_000)
        self.assertTrue(460_000 < m.code_size() < 520_000, m.code_size())
        self.assertTrue(m.fits())


class Tidying(unittest.TestCase):
    def test_headings_one_way(self):
        raw = "```markdown\n## Release notes\n🚀 Features\n- **Map**: new.\n\n**Bug Fixes:**\n- **Fleets**: fixed.\n" \
              "#### 🛠️ improvements\n- **Faster**: loads.\n### 🙌 Contributors\n- @x: thing\n```"
        self.assertEqual(g.tidy_notes(raw),
                         "### 🚀 Features\n- **Map**: new.\n\n### 🐞 Bug Fixes\n- **Fleets**: fixed.\n\n"
                         "### 🛠️ Improvements\n- **Faster**: loads.\n")

    def test_own_wording_and_repeats_are_merged(self):
        raw = ("# Stellaris Overseer 1.3.0\n## ✨ What's New\n- **Map**: new.\n  More about it.\n"
               "## Fixes and polish\n- **Fleets**: fixed.\n## New features\n- **Designs**: shown.\n"
               "## Thanks\n- @x for help\n")
        self.assertEqual(g.tidy_notes(raw),
                         "### 🚀 Features\n- **Map**: new.\n  More about it.\n- **Designs**: shown.\n\n"
                         "### 🐞 Bug Fixes\n- **Fleets**: fixed.\n")

    def test_paragraph_is_not_a_heading(self):
        raw = "### 🛠️ Improvements\nFixes a crash.\n- **Loads faster**: yes.\n"
        self.assertEqual(g.tidy_notes(raw), "### 🛠️ Improvements\nFixes a crash.\n- **Loads faster**: yes.\n")

    def test_no_bullets_is_none(self):
        self.assertIsNone(g.tidy_notes("### 🚀 Features\nNothing changed."))
        self.assertIsNone(g.tidy_notes(None))

    def test_bullet_named_like_a_heading_stays(self):
        self.assertEqual(g.tidy_notes("### Features\n- Features\n"), "### 🚀 Features\n- Features\n")


class NoDashes(unittest.TestCase):
    def test_dashes_between_words_go(self):
        cases = {
            '- **Megastructures**: Tracks megastructures across the galaxy\u2014including Dyson Swarm stages'
            '\u2014and rates each one.':
                '- **Megastructures**: Tracks megastructures across the galaxy, including Dyson Swarm stages, '
                'and rates each one.',
            '- **Galaxy map** \u2014 see the whole galaxy.': '- **Galaxy map**: see the whole galaxy.',
            '- **Galaxy map** - see the whole galaxy.': '- **Galaxy map**: see the whole galaxy.',
            '- Wars end in 5\u201310 years.': '- Wars end in 5 to 10 years.',
            '- Groups empires that fight together\u2014federations, pacts and guarantees\u2014inside one border.':
                '- Groups empires that fight together (federations, pacts and guarantees) inside one border.',
            '- Pick Day \u2013 or Blackout \u2013 in wire control.': '- Pick Day, or Blackout, in wire control.',
            '- Shows the Earth\u2013Mars route.': '- Shows the Earth-Mars route.',
            '- Old way -- new way.': '- Old way, new way.',
            '- Clear (\u2014 mostly) and done\u2014.': '- Clear (mostly) and done.',
            '- Front-line and before-and-after views (#2)': '- Front-line and before-and-after views (#2)',
            '* Starred bullet \u2014 kept': '* Starred bullet, kept',
            '### \U0001f41e Bug Fixes': '### \U0001f41e Bug Fixes',
        }
        for given, wanted in cases.items():
            self.assertEqual(g.no_dashes_line(given), wanted, given)

    def test_whole_notes_keep_their_lines(self):
        notes = "### \U0001f680 Features\n- **A**: one\u2014two.\n\n### \U0001f6e0\ufe0f Improvements\n- **B**: three."
        self.assertEqual(g.no_dashes(notes),
                         "### \U0001f680 Features\n- **A**: one, two.\n\n### \U0001f6e0\ufe0f Improvements\n- **B**: three.")
        self.assertNotRegex(g.no_dashes(notes), '[\u2014\u2013]')


class Credits(unittest.TestCase):
    def test_outside_pull_requests_are_credited_even_when_left_out(self):
        commits = [
            {'sha': 'a', 'subject': 'ci: build a macOS download in the release workflow (#4)', 'body': '',
             'files': ['.github/workflows/release.yml']},
            {'sha': 'b', 'subject': 'feat: Enable automatic updates on macOS', 'body': 'Swaps the program.\n',
             'files': ['crates/update/src/lib.rs']},
            {'sha': 'c', 'subject': 'feat: find Steam on macOS (#2)', 'body': '', 'files': ['crates/core/src/paths.rs']},
        ]
        prs = {'a': (4, 'kr0wab'), 'c': (2, 'kr0wab')}
        processed, detailed, credits = g.sort_commits(commits, 'U-LF/Stellaris-Overseer',
                                                      lookup=lambda r, s: prs.get(s))
        self.assertEqual(processed[g.FEATURES], ['Enable automatic updates on macOS', 'Find Steam on macOS (#2)'])
        self.assertEqual(detailed[g.FEATURES][0], ('Enable automatic updates on macOS', 'Swaps the program.', None))
        section = g.credits_section(credits)
        self.assertIn('- @kr0wab: Find Steam on macOS (#2)', section)
        self.assertIn('- @kr0wab: Build a macOS download in the release workflow (#4)', section)
        self.assertLess(section.index('(#2)'), section.index('(#4)'))

    def test_owner_and_bots_are_not_credited(self):
        commits = [{'sha': 'a', 'subject': 'feat: Add x (#5)', 'body': '', 'files': ['crates/a.rs']},
                   {'sha': 'b', 'subject': 'chore: bump (#6)', 'body': '', 'files': ['Cargo.lock']}]
        prs = {'a': (5, 'U-LF'), 'b': (6, 'dependabot[bot]')}
        _, _, credits = g.sort_commits(commits, 'U-LF/Stellaris-Overseer', lookup=lambda r, s: prs.get(s))
        self.assertEqual(credits, [])


class Sharing(unittest.TestCase):
    def test_fair_share(self):
        sections = [('a', 'a\n' * 10), ('b', 'b' * 99 + '\n') * 1, ('c', ('c' * 79 + '\n') * 400)]
        out = g.fair_share(sections, 4000)
        self.assertEqual(out[0], sections[0][1])
        self.assertEqual(out[1], sections[1][1])
        self.assertLessEqual(sum(map(len, out)), 4000)
        self.assertIn('more lines]', out[2])

    def test_big_files_share_equally(self):
        sections = [(n, (n * 79 + '\n') * 1000) for n in 'xyz']
        out = g.fair_share(sections, 30_000)
        self.assertTrue(all(9_000 < len(o) for o in out), [len(o) for o in out])
        self.assertLessEqual(sum(map(len, out)), 30_000)

    def test_noise(self):
        for p in ['README.md', 'CONTRIBUTING.md', 'ROADMAP.md', 'docs/guide.md', 'docs/a.png', 'crates/map/tests/fixtures.rs',
                  'crates/map/examples/dump.rs', '.github/workflows/release.yml', 'Cargo.lock']:
            self.assertTrue(g.is_noise(p), p)
        for p in ['crates/map/src/threat.rs', 'crates/webui/assets/map.js', 'Cargo.toml', 'export.toml']:
            self.assertFalse(g.is_noise(p), p)



class WhatPlayersHad(unittest.TestCase):
    """A fix counts as a bug fix only when players had the code it changes. Built on a throwaway git
    repository: a release, a new feature after it, a fix of that feature and a fix of released code."""

    def setUp(self):
        self.home, self.dir = os.getcwd(), tempfile.mkdtemp()
        os.chdir(self.dir)
        self.git('init', '-q', '-b', 'main')
        self.git('config', 'user.email', 'test@example.com')
        self.git('config', 'user.name', 'Test')
        self.git('config', 'commit.gpgsign', 'false')
        self.write('crates/app/src/old.rs', ['fn a() {}', 'fn b() {}', 'fn c() {}'])
        self.commit('feat: First release')
        self.git('tag', 'v1.0.0')
        self.write('crates/app/src/map.rs', ['fn map() {}', 'fn draw() { bug }'])
        self.write('crates/app/src/old.rs', ['fn a() {}', 'fn b() {}', 'fn c() {}', 'fn map_route() {}'])
        self.commit('feat: Add a map')
        self.feature = self.head()
        self.write('crates/app/src/map.rs', ['fn map() {}', 'fn draw() { fine }'])
        self.write('crates/app/src/old.rs', ['fn a() {}', 'fn b() {}', 'fn c() {}', 'fn map_route() { fixed }'])
        self.commit('fix: Draw the map right')
        self.new_fix = self.head()
        self.write('crates/app/src/old.rs', ['fn a() {}', 'fn b() { fixed }', 'fn c() {}', 'fn map_route() { fixed }'])
        self.write('crates/app/src/map.rs', ['fn map() { tidy }', 'fn draw() { fine }'])
        self.commit('fix: Correct b')
        self.old_fix = self.head()

    def tearDown(self):
        os.chdir(self.home)
        shutil.rmtree(self.dir, ignore_errors=True)

    def git(self, *args):
        return subprocess.check_output(['git', *args], stderr=subprocess.DEVNULL).decode()

    def head(self):
        return self.git('rev-parse', 'HEAD').strip()

    def write(self, path, lines):
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, 'w', encoding='utf-8', newline='\n') as f:
            f.write('\n'.join(lines) + '\n')

    def commit(self, message):
        self.git('add', '-A')
        self.git('commit', '-q', '-m', message)

    def test_a_fix_of_new_code_is_new(self):
        had, new = g.origin('v1.0.0', self.new_fix)
        self.assertEqual(had, {})
        self.assertEqual(new, {'crates/app/src/map.rs': 1, 'crates/app/src/old.rs': 1})
        self.assertTrue(g.only_new((had, new)))
        self.assertIn('not a bug fix', g.origin_note((had, new), 'v1.0.0'))

    def test_a_fix_of_released_code_is_a_fix(self):
        had, new = g.origin('v1.0.0', self.old_fix)
        self.assertEqual(had, {'crates/app/src/old.rs': 1})
        self.assertEqual(new, {'crates/app/src/map.rs': 1})
        self.assertFalse(g.only_new((had, new)))
        note = g.origin_note((had, new), 'v1.0.0')
        self.assertIn('players had in v1.0.0: crates/app/src/old.rs (1)', note)
        self.assertIn('which no player had: crates/app/src/map.rs (1)', note)

    def test_a_new_file_and_lines_added_to_an_old_one_are_new(self):
        had, new = g.origin('v1.0.0', self.feature)
        self.assertEqual(had, {'crates/app/src/old.rs': 1})   # the line it goes in after was released
        self.assertEqual(new, {'crates/app/src/map.rs': 2})

    def test_the_plain_list_leaves_out_fixes_players_never_had(self):
        processed, detailed, _ = g.sort_commits(g.read_commits('v1.0.0'), None, lookup=lambda r, s: None)
        self.assertEqual(processed[g.FIXES], ['Correct b'])
        self.assertEqual([t for t, *_ in detailed[g.FIXES]], ['Draw the map right', 'Correct b'])
        text = g.commit_text(detailed, 'v1.0.0')
        self.assertIn('- Draw the map right\n    [All the code it changes was added after v1.0.0', text)

    def test_a_file_renamed_since_the_release_keeps_its_age(self):
        self.git('mv', 'crates/app/src/old.rs', 'crates/app/src/moved.rs')
        self.commit('refactor: Rename old.rs')
        self.write('crates/app/src/moved.rs', ['fn a() {}', 'fn b() { fixed }', 'fn c() { fixed too }',
                                               'fn map_route() { fixed }'])
        self.commit('fix: Correct c')
        had, new = g.origin('v1.0.0', self.head())
        self.assertEqual(had, {'crates/app/src/moved.rs': 1})
        self.assertEqual(new, {})

    def test_the_first_release_has_no_origin(self):
        self.assertIsNone(g.origin(None, self.new_fix))


if __name__ == '__main__':
    unittest.main()
