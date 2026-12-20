from playwright.sync_api import sync_playwright

with sync_playwright() as engine:
    browser = engine.chromium.launch()
    for width in (1280, 390, 320):
        page = browser.new_page(viewport={"width": width, "height": 850})
        errors = []
        page.on("pageerror", lambda e, errors=errors: errors.append(str(e)))
        page.on("requestfailed", lambda r, errors=errors: errors.append(r.url))
        page.on(
            "response",
            lambda r, errors=errors: errors.append(r.url) if r.status >= 400 else None,
        )
        page.goto("https://ahvnavs.github.io/Lifeline/", wait_until="networkidle")
        print(
            width,
            page.locator("#install").inner_text()[:65],
            page.evaluate("document.documentElement.scrollWidth"),
        )
        page.screenshot(path=f"site-{width}.png", full_page=True)
        page.keyboard.press("Tab")
        assert page.evaluate("document.activeElement.matches(':focus-visible')")
        page.click("#theme-toggle")
        for link in page.locator("a[href^='#']").all():
            assert page.locator(link.get_attribute("href")).count()
        for chip in page.locator("[data-cmd]").all():
            chip.click()
        output = page.locator("#pg-output")
        for phrase in ("Modified", "Restored", "Undid", "NOT executed"):
            assert phrase in output.inner_text()
        for cmd in (
            "help",
            "lifeline status",
            "lifeline forks",
            "lifeline history",
            "lifeline restore cp_sim_0001 --dry-run",
            "unknown",
        ):
            page.fill("#pg-input", cmd)
            page.press("#pg-input", "Enter")
        assert "Unsupported" in output.inner_text()
        page.click("#pg-reset")
        assert "reset" in output.inner_text()
        assert not errors, errors
        assert page.evaluate("document.documentElement.scrollWidth") <= width
    browser.close()
