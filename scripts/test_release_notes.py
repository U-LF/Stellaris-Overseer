"""Tests for generate_release_notes.py: model order, what each Gemini error leads to, the tidying of
Gemini's notes, contributor credits and the fair sharing of the diff. No network and no API key needed:
Gemini is a stand-in that answers each call from a script.

    python -m unittest scripts/test_release_notes.py
"""

import os
import sys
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
        self.calls = []

    def list(self):
        if self.list_error:
            raise self.list_error
        return [n if isinstance(n, Model) else Model(n) for n in self.names]

    def generate_content(self, model, contents):
        self.calls.append(model)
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
    notes = g.generate_ai_notes(material or FakeMaterial(), 'key', client, sleep=clock.sleep, clock=clock)
    return notes, clock


MODELS = ['gemini-3.8-flash', 'gemini-3.6-flash', 'gemini-flash-latest']


class ModelOrder(unittest.TestCase):
    def test_order(self):
        names = ['gemini-3.6-flash', 'gemini-flash-latest', 'gemini-3.1-flash-lite', 'gemini-3.8-flash',
                 'gemini-3-flash-preview', 'gemini-3.5-flash-lite', 'gemini-3.7-flash', 'gemini-2.5-flash',
                 'gemini-3.8-flash-image', 'gemini-3.8-flash-tts', Model('text-embedding-5', ['embedContent'])]
        models, err = g.pick_models(FakeClient(names))
        self.assertIsNone(err)
        self.assertEqual(models, ['gemini-3.8-flash', 'gemini-3.7-flash', 'gemini-3.6-flash', 'gemini-flash-latest',
                                  'gemini-3.5-flash-lite', 'gemini-3.1-flash-lite', 'gemini-3-flash-preview'])

    def test_listing_fails(self):
        models, err = g.pick_models(FakeClient([], list_error=plain_error(500, 'INTERNAL')))
        self.assertEqual(models, ['gemini-flash-latest'])
        self.assertIsNotNone(err)

    def test_override(self):
        os.environ['GEMINI_MODEL'] = 'a, b'
        try:
            self.assertEqual(g.pick_models(FakeClient([]))[0], ['a', 'b'])
        finally:
            del os.environ['GEMINI_MODEL']


class Switching(unittest.TestCase):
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
        self.assertEqual(c.models.calls, ['gemini-3.8-flash'] * 3 + ['gemini-3.6-flash'])
        self.assertEqual(clock.slept, [10, 20])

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
        self.assertEqual(c.models.calls, ['gemini-3.8-flash'] * 3 + ['gemini-3.6-flash'])
        self.assertEqual(clock.slept, [20, 40])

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
        names = ['m%d' % i for i in range(20)]
        c = FakeClient(names, {n: [plain_error(503, 'UNAVAILABLE')] for n in names})
        os.environ['GEMINI_MODEL'] = ','.join(names)
        try:
            notes, clock = run(c)
        finally:
            del os.environ['GEMINI_MODEL']
        self.assertIsNone(notes)
        self.assertLessEqual(clock.now, g.TOTAL_SECONDS)

    def test_network_error_retries(self):
        c = FakeClient(MODELS, {'gemini-3.8-flash': [TimeoutError('read timed out'), Answer(NOTES)]})
        notes, clock = run(c)
        self.assertEqual(notes, NOTES)
        self.assertEqual(clock.slept, [5])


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
        self.assertEqual(detailed[g.FEATURES][0], ('Enable automatic updates on macOS', 'Swaps the program.'))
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
        for p in ['README.md', 'CONTRIBUTING.md', 'docs/a.png', 'crates/map/tests/fixtures.rs',
                  'crates/map/examples/dump.rs', '.github/workflows/release.yml', 'Cargo.lock']:
            self.assertTrue(g.is_noise(p), p)
        for p in ['crates/map/src/threat.rs', 'crates/webui/assets/map.js', 'Cargo.toml', 'export.toml']:
            self.assertFalse(g.is_noise(p), p)


if __name__ == '__main__':
    unittest.main()
