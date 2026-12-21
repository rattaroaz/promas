import { expect, test, type Page } from "@playwright/test";
import { home, waitForFit } from "../support/app";

const VIEWPORTS = [
  { width: 1024, height: 768 },
  { width: 1280, height: 800 },
  { width: 1400, height: 900 },
] as const;

async function setMode(page: Page, mode: "read-write" | "read-only" | "unreadable") {
  await page.addInitScript((value) => {
    sessionStorage.setItem("e2e-db-mode", value);
  }, mode);
}

async function layoutReport(page: Page) {
  return page.evaluate(() => {
    const root = document.documentElement;
    const pane =
      document.querySelector(".dos-browse-body, .dos-browse, .dos-content, .dos-screen") ??
      document.body;
    return {
      scrollWidth: root.scrollWidth,
      clientWidth: root.clientWidth,
      bodyScrollWidth: document.body.scrollWidth,
      bodyClientWidth: document.body.clientWidth,
      fit: root.style.getPropertyValue("--fit-scale") || getComputedStyle(root).getPropertyValue("--fit-scale"),
      paneHeight: (pane as HTMLElement).clientHeight,
    };
  });
}

async function screenBox(page: Page) {
  return page.locator(".dos-screen").evaluate((el) => {
    const box = el.getBoundingClientRect();
    return { top: Math.round(box.top), height: Math.round(box.height) };
  });
}

function parseRgb(value: string): [number, number, number] {
  const m = value.match(/rgba?\((\d+),\s*(\d+),\s*(\d+)/);
  if (!m) return [0, 0, 0];
  return [Number(m[1]), Number(m[2]), Number(m[3])];
}

function relLuminance([r, g, b]: [number, number, number]) {
  const lin = [r, g, b].map((c) => {
    const s = c / 255;
    return s <= 0.03928 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * lin[0] + 0.7152 * lin[1] + 0.0722 * lin[2];
}

async function contrastOf(locator: ReturnType<Page["locator"]> | ReturnType<Page["getByRole"]>) {
  const colors = await locator.evaluate((el) => {
    const style = getComputedStyle(el);
    return { fg: style.color, bg: style.backgroundColor };
  });
  const l1 = relLuminance(parseRgb(colors.fg));
  const l2 = relLuminance(parseRgb(colors.bg));
  const [hi, lo] = l1 > l2 ? [l1, l2] : [l2, l1];
  return (hi + 0.05) / (lo + 0.05);
}

async function bannerBox(page: Page) {
  return page.locator(".view-only-banner").evaluate((el) => {
    const box = el.getBoundingClientRect();
    return {
      top: box.top,
      left: box.left,
      right: box.right,
      bottom: box.bottom,
      height: Math.round(box.height),
    };
  });
}

async function expectBannerDoesNotCoverControls(page: Page) {
  const banner = await bannerBox(page);
  expect(banner.height).toBe(64);
  const hits = await page.evaluate(() => {
    const bannerEl = document.querySelector(".view-only-banner");
    if (!bannerEl) return ["missing banner"];
    const bannerRect = bannerEl.getBoundingClientRect();
    const nodes = [
      ...document.querySelectorAll("button, input, .dos-messagebar, .dos-msg"),
    ];
    const problems: string[] = [];
    for (const node of nodes) {
      if (bannerEl.contains(node)) continue;
      const rect = node.getBoundingClientRect();
      if (rect.width < 1 || rect.height < 1) continue;
      const overlap =
        bannerRect.left < rect.right &&
        bannerRect.right > rect.left &&
        bannerRect.top < rect.bottom &&
        bannerRect.bottom > rect.top;
      if (overlap) {
        problems.push(
          `${node.className || node.tagName} overlaps banner`
        );
      }
    }
    return problems;
  });
  expect(hits, hits.join("; ")).toEqual([]);
}

async function expectCompanyListBlockedWrite(page: Page) {
  const before = await screenBox(page);
  await page.keyboard.press("Control+S");
  await expect(page.locator(".view-only-banner")).toContainText(
    /Changes cannot be saved in View-Only mode/i
  );
  await expect(page.locator(".view-only-toast")).toHaveCount(0);
  await expectBannerDoesNotCoverControls(page);
  const after = await screenBox(page);
  expect(after.top).toBe(before.top);
  expect(after.height).toBe(before.height);
  await expect(page.locator(".dos-messagebar")).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(page.locator(".view-only-banner")).toContainText(/View-Only mode/i);
}

async function expectInvoiceBlockedWrite(page: Page) {
  const before = await screenBox(page);
  await page.keyboard.press("Control+S");
  await expect(page.locator(".view-only-banner")).toContainText(
    /Changes cannot be saved in View-Only mode/i
  );
  await expect(page.locator(".view-only-toast")).toHaveCount(0);
  await expectBannerDoesNotCoverControls(page);
  const neu = page.getByRole("button", { name: /^New Invoice$/i });
  await expect(neu).toBeVisible();
  const covered = await neu.evaluate((el) => {
    const banner = document.querySelector(".view-only-banner");
    if (!banner) return true;
    const a = banner.getBoundingClientRect();
    const b = el.getBoundingClientRect();
    return a.left < b.right && a.right > b.left && a.top < b.bottom && a.bottom > b.top;
  });
  expect(covered).toBe(false);
  await expect(page.locator(".dos-statusbar")).toBeVisible();
  const hintCovered = await page.locator(".dos-statusbar").evaluate((el) => {
    const banner = document.querySelector(".view-only-banner");
    if (!banner) return true;
    const a = banner.getBoundingClientRect();
    const b = el.getBoundingClientRect();
    return a.left < b.right && a.right > b.left && a.top < b.bottom && a.bottom > b.top;
  });
  expect(hintCovered).toBe(false);
  const after = await screenBox(page);
  expect(after.top).toBe(before.top);
  expect(after.height).toBe(before.height);
  await page.getByRole("button", { name: /3\.\s*Invoice Process/i }).count();
  await page.keyboard.press("Escape");
  await expect(page.locator(".view-only-banner")).toContainText(/View-Only mode/i);
}

async function expectNoOverflow(page: Page) {
  const report = await layoutReport(page);
  expect(report.scrollWidth, JSON.stringify(report)).toBeLessThanOrEqual(report.clientWidth);
  expect(report.bodyScrollWidth, JSON.stringify(report)).toBeLessThanOrEqual(
    report.bodyClientWidth + 1
  );
  const fit = Number.parseFloat(report.fit || "1");
  expect(fit).toBeCloseTo(1, 5);
}

test.describe("v2.17.0 view-only and recovery", () => {
  for (const viewport of VIEWPORTS) {
    test(`view-only banner and guards at ${viewport.width}x${viewport.height}`, async ({
      page,
    }) => {
      await page.setViewportSize(viewport);
      await home(page);
      await waitForFit(page);
      const before = await layoutReport(page);

      await setMode(page, "read-only");
      await page.goto("/");
      await expect(page.getByRole("status")).toContainText(/View-Only mode/i);
      await expect(page.getByRole("status")).not.toContainText(/read-only.*read-only/i);
      await expect(page.getByRole("button", { name: "Retry" })).toBeVisible();
      await waitForFit(page);
      await expectNoOverflow(page);

      if (viewport.width === 1024 && viewport.height === 768) {
        const after = await layoutReport(page);
        expect(after.paneHeight).toBeGreaterThanOrEqual(before.paneHeight * 0.75);
      }

      await page.getByRole("button", { name: /3\.\s*Invoice Process/i }).click();
      const companyNo = page.getByRole("textbox", { name: "Company NO" });
      await companyNo.fill("?");
      await companyNo.press("Enter");
      await expect(page.getByRole("button", { name: /^Ins Add$/i })).toHaveCount(0);
      await expect(page.locator(".dos-messagebar")).not.toContainText(/Ins=Add/i);
      await page.getByRole("button", { name: /1000\s+ACME/i }).click();
      await page.getByRole("button", { name: /01\s+Bldg A/i }).click();
      const neu = page.getByRole("button", { name: /^New Invoice$/i });
      await expect(neu).toBeVisible();
      await expect(neu).toBeDisabled();
      await expectNoOverflow(page);
    });

    test(`unreadable recovery screen at ${viewport.width}x${viewport.height}`, async ({
      page,
    }) => {
      await page.setViewportSize(viewport);
      await setMode(page, "unreadable");
      await page.goto("/");
      await expect(page.getByRole("main")).toContainText(/Cannot open the database/i);
      await expect(
        page.locator(".db-recovery-path-value")
      ).toHaveText("C:\\Users\\dkskm\\Dropbox\\dksk\\promas.db");
      await expect(page.locator(".db-recovery-reason")).not.toContainText(
        "C:\\Users\\dkskm\\Dropbox\\dksk\\promas.db"
      );
      const cardTop = await page.locator(".db-recovery-card").evaluate((el) =>
        Math.round(el.getBoundingClientRect().top)
      );
      expect(cardTop).toBe(128);
      await expect(page.getByRole("button", { name: "Retry" })).toBeVisible();
      await expect(page.getByRole("button", { name: "Change Database" })).toBeVisible();
      await waitForFit(page);
      await expectNoOverflow(page);
      const overflowY = await page.evaluate(() => document.documentElement.scrollHeight > document.documentElement.clientHeight + 1);
      expect(overflowY).toBe(false);
    });
  }

  test("retry clears the view-only banner when the database is writable again", async ({
    page,
  }) => {
    await page.setViewportSize({ width: 1280, height: 800 });
    await page.addInitScript(() => {
      sessionStorage.setItem("e2e-db-mode", "read-only");
      sessionStorage.setItem("e2e-retry-ok", "1");
    });
    await page.goto("/");
    await expect(page.getByRole("status")).toContainText(/View-Only mode/i);
    await page.getByRole("button", { name: "Retry" }).click();
    await expect(page.getByRole("status")).toHaveCount(0);
    await expect(page.getByRole("button", { name: /3\.\s*Invoice Process/i })).toBeVisible();
  });

  test("focused view-only and recovery buttons keep readable contrast", async ({
    page,
  }) => {
    await page.setViewportSize({ width: 1280, height: 800 });
    await setMode(page, "read-only");
    await page.goto("/");
    const retry = page.getByRole("button", { name: "Retry" });
    await retry.focus();
    const bannerContrast = await contrastOf(retry);
    expect(bannerContrast).toBeGreaterThanOrEqual(4.5);

    await setMode(page, "unreadable");
    await page.goto("/");
    for (const name of ["Retry", "Change Database"]) {
      const btn = page.getByRole("button", { name });
      await btn.focus();
      expect(await contrastOf(btn), name).toBeGreaterThanOrEqual(4.5);
    }
    const primary = page.locator(".db-recovery .dos-btn.db-recovery-primary");
    await expect(primary).toHaveCSS("background-color", "rgb(0, 170, 170)");
  });

  for (const viewport of VIEWPORTS) {
    test(`Ctrl+S blocked-write stays in the banner at ${viewport.width}x${viewport.height}`, async ({
      page,
    }) => {
      await page.setViewportSize(viewport);
      await setMode(page, "read-only");
      await page.goto("/");
      await page.getByRole("button", { name: /3\.\s*Invoice Process/i }).click();
      const companyNo = page.getByRole("textbox", { name: "Company NO" });
      await companyNo.fill("?");
      await companyNo.press("Enter");
      await expectCompanyListBlockedWrite(page);
      const companyNoAgain = page.getByRole("textbox", { name: "Company NO" });
      await companyNoAgain.fill("?");
      await companyNoAgain.press("Enter");
      await page.getByRole("button", { name: /1000\s+ACME/i }).click();
      await page.getByRole("button", { name: /01\s+Bldg A/i }).click();
      await expect(page.getByRole("button", { name: /^New Invoice$/i })).toBeVisible();
      await expectInvoiceBlockedWrite(page);
    });
  }

  test("view-only retry and Ctrl+S do not shift the screen", async ({ page }) => {
    await page.setViewportSize({ width: 1024, height: 768 });
    await setMode(page, "read-only");
    await page.goto("/");
    await expect(page.locator(".view-only-banner")).toHaveCount(1);
    const before = await screenBox(page);
    await page.keyboard.press("Control+S");
    await expect(page.locator(".view-only-banner")).toContainText(
      /Changes cannot be saved in View-Only mode/i
    );
    await expect(page.locator(".view-only-toast")).toHaveCount(0);
    await expect(page.locator(".view-only-banner")).toHaveCount(1);
    const afterSave = await screenBox(page);
    expect(afterSave.top).toBe(before.top);
    expect(afterSave.height).toBe(before.height);
    await page.keyboard.press("Escape");
    await expect(page.locator(".view-only-banner")).toContainText(/View-Only mode/i);

    await page.keyboard.press("Control+S");
    await expect(page.locator(".view-only-banner")).toContainText(
      /Changes cannot be saved in View-Only mode/i
    );
    await page.getByRole("button", { name: /3\.\s*Invoice Process/i }).click();
    await expect(page.locator(".view-only-banner")).toContainText(/View-Only mode/i);

    await page.goto("/");
    const beforeRetry = await screenBox(page);
    await page.getByRole("button", { name: "Retry" }).click();
    await expect(page.locator(".view-only-banner")).toHaveCount(1);
    await expect(page.locator(".view-only-banner-note")).toHaveCount(0);
    const afterRetry = await screenBox(page);
    expect(afterRetry.top).toBe(beforeRetry.top);
    expect(afterRetry.height).toBe(beforeRetry.height);
  });

  test("recovery retry does not repeat the reason or path", async ({ page }) => {
    await page.setViewportSize({ width: 1280, height: 800 });
    await setMode(page, "unreadable");
    await page.goto("/");
    await page.getByRole("button", { name: "Retry" }).click();
    await expect(page.locator(".db-recovery-note")).toHaveText(
      "Retry failed — the database file is still unreadable."
    );
    const pathHits = await page.getByText("C:\\Users\\dkskm\\Dropbox\\dksk\\promas.db").count();
    expect(pathHits).toBe(1);
    await expect(page.locator(".db-recovery-reason")).not.toContainText(
      "C:\\Users\\dkskm\\Dropbox\\dksk\\promas.db"
    );
  });

  test("settings switch to a writable database clears view-only mode", async ({
    page,
  }) => {
    await page.setViewportSize({ width: 1280, height: 800 });
    await page.addInitScript(() => {
      sessionStorage.setItem("e2e-db-mode", "read-only");
      sessionStorage.setItem("e2e-pick-db", "D:\\data\\live.db");
    });
    await page.goto("/");
    await expect(page.locator(".view-only-banner")).toBeVisible();
    await page.getByRole("button", { name: /8\.\s*Settings/i }).click();
    await page.getByRole("button", { name: /Choose Location of Database/i }).click();
    await page.getByRole("button", { name: /Open Existing Database/i }).click();
    await expect(page.locator(".view-only-banner")).toHaveCount(0);
  });

  test("print media hides the view-only banner", async ({ page }) => {
    await page.setViewportSize({ width: 1280, height: 800 });
    await setMode(page, "read-only");
    await page.goto("/");
    await expect(page.getByRole("status")).toBeVisible();
    await page.emulateMedia({ media: "print" });
    await expect(page.locator(".view-only-banner")).toBeHidden();
  });
});
