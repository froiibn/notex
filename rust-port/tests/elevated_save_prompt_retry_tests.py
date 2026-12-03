"""Pure scheduling tests; no windows are created and no UAC action is taken."""
import contextlib
import importlib.util
import io
from pathlib import Path
import unittest


class PromptScheduleTests(unittest.TestCase):
    def run_schedule(self, *, visible_at, ready_at, enabled=lambda _: True, timeout=5):
        spec = importlib.util.spec_from_file_location("large_save_prompt_model", Path(__file__).with_name("native_elevated_save_large_smoke.py"))
        module = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(module)
        now = [0.0]
        posts = []
        class Process:
            returncode = None
            def poll(self): return None
        class User:
            def IsWindowEnabled(self, hwnd): return enabled(now[0]) if hwnd == 10 else now[0] >= ready_at
            def IsWindowVisible(self, hwnd): return now[0] >= visible_at if hwnd == 20 else now[0] >= ready_at
            def GetDlgItem(self, hwnd, identity): return identity + 100 if now[0] >= ready_at else 0
        module.monotonic = lambda: now[0]
        module.sleep = lambda delay: now.__setitem__(0, now[0] + delay)
        module.post = lambda hwnd, message, command: posts.append(now[0])
        module.user32 = User()
        module.windows = lambda process, **kwargs: [20] if now[0] >= visible_at else []
        with contextlib.redirect_stdout(io.StringIO()):
            result = module.request_app_prompt(Process(), 10, timeout=timeout)
        return result, posts, now[0]

    def test_lost_first_save_retries_after_one_second(self):
        result, posts, _ = self.run_schedule(visible_at=1.5, ready_at=1.8)
        self.assertEqual(result, 20)
        self.assertEqual(len(posts), 2)
        self.assertGreaterEqual(posts[1] - posts[0], 1)

    def test_seen_prompt_stops_posts_while_buttons_construct(self):
        result, posts, finished = self.run_schedule(visible_at=0.3, ready_at=2.5)
        self.assertEqual(result, 20)
        self.assertEqual(len(posts), 1)
        self.assertGreaterEqual(finished, 2.5)

    def test_disabled_main_waits_without_posting(self):
        _, posts, _ = self.run_schedule(visible_at=2.5, ready_at=2.6, enabled=lambda time: time >= 2)
        self.assertEqual(len(posts), 1)
        self.assertGreaterEqual(posts[0], 2)

    def test_retries_have_strict_maximum(self):
        with self.assertRaisesRegex(AssertionError, "ordinary Save posts=3"):
            self.run_schedule(visible_at=100, ready_at=100, timeout=6)


if __name__ == "__main__":
    unittest.main()
