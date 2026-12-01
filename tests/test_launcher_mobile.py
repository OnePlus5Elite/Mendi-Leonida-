import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
HTML = (ROOT / "launcher" / "index.html").read_text(encoding="utf-8")
START = HTML.index("@media (max-width: 560px) {")
SHORT = HTML.index("@media (max-width: 560px) and (max-height: 720px)", START)
REDUCED = HTML.index("@media (prefers-reduced-motion: reduce)", SHORT)
MOBILE = HTML[START:SHORT]
SHORT_MOBILE = HTML[SHORT:REDUCED]


class MobileLauncherTests(unittest.TestCase):
    def test_the_page_uses_the_whole_phone_screen(self):
        self.assertIn('viewport-fit=cover', HTML)
        self.assertEqual(HTML.count("{"), HTML.count("}"))
        self.assertIn("html, body { height: 100dvh; }", MOBILE)
        self.assertIn("padding: calc(env(safe-area-inset-top) + 70px) 10px calc(env(safe-area-inset-bottom) + 78px)", MOBILE)
        self.assertIn("@media (max-width: 560px) and (max-height: 720px)", SHORT_MOBILE)

    def test_navigation_is_a_bottom_glass_pill(self):
        nav = MOBILE[MOBILE.index(".top nav {"):MOBILE.index(".top nav::-webkit-scrollbar")]
        self.assertIn("position: fixed", nav)
        self.assertIn("bottom: calc(env(safe-area-inset-bottom) + 8px)", nav)
        self.assertIn("overflow-x: auto", nav)
        self.assertIn("radial-gradient", nav)
        self.assertIn("min-height: 44px", MOBILE[MOBILE.index(".top nav a {"):MOBILE.index(".avatar {")])
        self.assertIn('matchMedia("(max-width: 560px)").matches', HTML)
        self.assertIn('scrollIntoView({ behavior: "auto", block: "nearest", inline: "center" })', HTML)

    def test_play_and_settings_fit_one_hand(self):
        self.assertIn(".app { display: block;", MOBILE)
        self.assertIn(".settings { display: block; }", MOBILE)
        self.assertIn(".field { grid-template-columns: minmax(0, 1fr);", MOBILE)
        self.assertIn("width: 100%; min-width: 0; min-height: 56px", MOBILE)
        self.assertIn("font-size: 16px", MOBILE)
        self.assertIn("width: 100%; max-width: none;", MOBILE)

    def test_force_sm66_button_is_on_the_play_page(self):
        self.assertIn('<button class="btn sm66" type="button" id="force-sm66"', HTML)
        self.assertIn('aria-pressed="false"', HTML[HTML.index("id=\"force-sm66\"") - 60:HTML.index("id=\"force-sm66\"") + 60])
        self.assertIn("Force SM6.6 report: ", HTML)
        self.assertIn('$("force-sm66").addEventListener("click", () => change({ force_sm66: !S.settings.force_sm66 }))', HTML)
        self.assertIn("force_sm66: false", HTML)
        self.assertIn('if (s.force_sm66) a.push("-ForceSM66")', HTML)

    def test_phone_interactions_and_glass_are_explicit(self):
        self.assertIn("touch-action: manipulation", MOBILE)
        self.assertIn("-webkit-tap-highlight-color: transparent", MOBILE)
        self.assertIn("-webkit-overflow-scrolling: touch", MOBILE)
        self.assertIn("-webkit-backdrop-filter", HTML)
        self.assertIn("backdrop-filter: blur(26px) saturate(180%)", HTML)


if __name__ == "__main__":
    unittest.main()
