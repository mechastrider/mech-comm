import assert from "node:assert/strict";
import { chromium } from "playwright";

const [address, publicAddress] = process.argv.slice(2);
const publicURL = new URL(publicAddress);
if (!publicURL.pathname.endsWith("/")) publicURL.pathname += "/";

const browser = await chromium.launch();
try {
  for (const width of [1440, 1024, 820, 390, 320]) {
    const page = await browser.newPage({ viewport: { width, height: 900 } });
    const errors = [];
    page.on("pageerror", error => errors.push(error.message));
    page.on("requestfailed", request => errors.push(request.url()));
    page.on("response", response => {
      if (!response.ok() && response.status() >= 400) errors.push(response.url());
    });
    await page.goto(address);
    assert.equal(await page.locator('link[rel="canonical"]').getAttribute("href"), publicURL.href);
    assert.equal(await page.locator('[property="og:url"]').getAttribute("content"), publicURL.href);
    const card = "assets/social-card.jpg";
    for (const selector of ['[property="og:image"]', '[name="twitter:image"]']) {
      assert.equal(await page.locator(selector).getAttribute("content"), new URL(card, publicURL).href);
    }
    await page.evaluate(async card => {
      const preview = new Image();
      preview.src = card;
      await preview.decode();
      for (const img of document.images) {
        img.loading = "eager";
        await img.decode();
      }
    }, card);
    assert.equal(await page.locator(".cta").first().getAttribute("href"),
      "https://github.com/mechastrider/mech-comm/releases");
    await page.locator('nav a[href="#start"]').click();
    assert.equal(new URL(page.url()).hash, "#start");
    assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth));
    assert.deepEqual(errors, []);
    await page.close();
  }
} finally {
  await browser.close();
}
