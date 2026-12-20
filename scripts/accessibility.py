"""Run with playwright and a local axe-core JS bundle. Optional deployed URL."""

import sys
from pathlib import Path

from playwright.sync_api import sync_playwright

url = sys.argv[2] if len(sys.argv) > 2 else Path("site/index.html").resolve().as_uri()
with sync_playwright() as engine:
    browser = engine.chromium.launch()
    for width, theme in [(1280, "light"), (320, "dark"), (640, "light")]:
        p = browser.new_page(
            viewport={"width": width, "height": 760},
            color_scheme=theme,
            reduced_motion="reduce",
        )
        p.goto(url, wait_until="networkidle")
        p.add_script_tag(path=sys.argv[1])
        assert (
            p.evaluate("getComputedStyle(document.documentElement).scrollBehavior")
            == "auto"
        )
        if width == 640:
            p.add_style_tag(content="html, body {font-size:200% !important}")
        assert p.evaluate("document.documentElement.scrollWidth") <= width

        def scan(p=p, width=width, theme=theme):
            issues = p.evaluate(
                """async()=> (await axe.run({runOnly:{type:'tag',values:['wcag2a','wcag2aa','wcag21a','wcag21aa','wcag22aa']}})).violations.map(v=>[v.id,v.nodes.map(n=>n.target)])"""
            )
            print(width, theme, issues, flush=True)
            assert not issues

        scan()
        seen = []
        for _ in range(50):
            p.keyboard.press("Tab")
            el = p.locator(":focus")
            assert el.count() and el.evaluate(
                """e=>{const b=e.getBoundingClientRect();return e.matches(':focus-visible')&&getComputedStyle(e).outlineStyle!='none'&&b.bottom>0&&b.top<innerHeight}"""
            ), seen
            name = (
                el.get_attribute("id")
                or el.get_attribute("data-cmd")
                or el.inner_text()
            )
            seen.append(name)
            if name == "theme-toggle":
                p.keyboard.press("Enter")
                assert p.locator("html").get_attribute("data-theme") != theme
            if name.startswith("lifeline "):
                p.keyboard.press("Enter")
            if name.startswith("lifeline run"):
                break
        output = p.locator("#pg-output")
        for text in ["Modified", "Restored", "Undid", "NOT executed"]:
            assert text in output.inner_text(), seen
        assert "log" in output.aria_snapshot()
        for _ in range(20):
            p.keyboard.press("Shift+Tab")
            if p.locator("#pg-input:focus").count():
                break
        for cmd in [
            "help",
            "lifeline history",
            "lifeline status",
            "lifeline forks",
            "lifeline restore cp_sim_0001 --dry-run",
            "invalid",
        ]:
            p.keyboard.type(cmd)
            p.keyboard.press("Enter")
        assert "Unsupported" in output.inner_text()
        scan()
        for _ in range(4):
            p.keyboard.press("Shift+Tab")
            if p.locator("#pg-reset:focus").count():
                break
        p.keyboard.press("Enter")
        assert "reset" in output.inner_text()
        p.close()
