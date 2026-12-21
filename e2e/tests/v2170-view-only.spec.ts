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
      await expect(page.getByRole("status")).toContainText(/View-Only/i);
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
    await expect(page.getByRole("status")).toContainText(/View-Only/i);
    await page.getByRole("button", { name: "Retry" }).click();
    await expect(page.getByRole("status")).toHaveCount(0);
    await expect(page.getByRole("button", { name: /3\.\s*Invoice Process/i })).toBeVisible();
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
