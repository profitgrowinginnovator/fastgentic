import assert from "node:assert/strict";

export async function checkSessionLayout(page) {
  const original = page.viewportSize();
  try {
    for (const width of [1366, 390]) {
      await page.setViewportSize({ width, height: 800 });
      await page.locator(".live-session").waitFor();
      const layout = await page.evaluate(() => {
        const summary = document.querySelector(".live-session");
        const transcript = document.querySelector(".transcript");
        const style = getComputedStyle(summary);
        window.scrollTo(0, document.documentElement.scrollHeight);
        return {
          gutter: Math.min(
            parseFloat(style.paddingLeft),
            parseFloat(style.paddingRight),
          ),
          overflow: document.documentElement.scrollWidth - innerWidth,
          height: transcript.clientHeight,
          clipped: transcript.scrollHeight - transcript.clientHeight,
          bottom: transcript.getBoundingClientRect().bottom - innerHeight,
        };
      });
      assert(
        layout.gutter >= 16 && layout.overflow <= 0,
        JSON.stringify(layout),
      );
      assert(
        layout.height > 0 && layout.clipped <= 1 && layout.bottom <= 1,
        JSON.stringify(layout),
      );
    }
  } finally {
    if (original) await page.setViewportSize(original);
    await page.evaluate(() => window.scrollTo(0, 0));
  }
}
