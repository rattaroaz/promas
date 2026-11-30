import { expect, test, type Page } from "@playwright/test";
import { openMain, waitForFit } from "../support/app";

async function runReport(page: Page, name: RegExp) {
  await openMain(page, /6\.\s*Reports Menu/i);
  await page.getByRole("button", { name }).click();
  await page.getByRole("button", { name: /^Run$/i }).click();
  await expect(page.locator(".dos-report .dos-browse-body")).toBeVisible();
  await waitForFit(page);
}

test.describe("sales analysis", () => {
  test("lists Invoice#, Inv_Date, Inv_amount, PayDate, Check#, Payamount, Balance with one line per payment", async ({ page }) => {
    await runReport(page, /Sales Analysis/i);

    const header = page.locator(".dos-report .browse-grid-header > *");
    await expect(header).toHaveText([
      "Invoice#",
      /^Inv_Date/,
      "Inv_amount",
      "PayDate",
      "Check#",
      "Payamount",
      "Balance",
    ]);

    const cells = (row: number) =>
      page.locator(".dos-report .dos-browse-body .dos-row").nth(row).locator("> div");
    await expect(cells(0)).toHaveText(["1", "01/15/2026", "250.00", "", "D-100", "50.00", "120.00"]);
    await expect(cells(1)).toHaveText(["", "", "", "01/20/2026", "CHK-2001", "80.00", ""]);
    await expect(page.locator(".dos-report .dos-total")).toContainText("130.00");

    // Each header starts where its column starts.
    const lefts = await page.evaluate(() => {
      const left = (el: Element) => Math.round(el.getBoundingClientRect().left);
      const head = [...document.querySelectorAll(".dos-report .browse-grid-header > *")].map(left);
      const row = [...document.querySelectorAll(".dos-report .dos-browse-body .dos-row")][0];
      return { head, row: [...row.children].map(left) };
    });
    expect(lefts.row).toEqual(lefts.head);
  });

  test("Invoice Register keeps its own columns", async ({ page }) => {
    await runReport(page, /Invoice Register/i);
    await expect(page.locator(".dos-report .browse-grid-header > *")).toHaveText([
      /^Inv_Date/,
      "InvNo",
      /^Com/,
      "Pro",
      "Sales_Amt",
      "Deposit",
      "Sales_Bal",
      "PayTotal",
      "Balance",
    ]);
  });
});

test.describe("printing", () => {
  for (const name of [/Sales Analysis/i, /Invoice Register/i, /Open Receivables Aging/i]) {
    test(`${name.source} prints black text on a white page`, async ({ page }) => {
      await runReport(page, name);
      await page.emulateMedia({ media: "print" });
      const problems = await page.evaluate(() => {
        const rgb = (value: string) => {
          const m = value.match(/rgba?\(([^)]+)\)/);
          if (!m) return null;
          const [r, g, b, a = 1] = m[1].split(",").map((v) => parseFloat(v));
          return { r, g, b, a };
        };
        const out: string[] = [];
        for (const el of document.querySelectorAll("#root *")) {
          const box = el.getBoundingClientRect();
          if (box.width === 0 || box.height === 0) continue;
          const style = getComputedStyle(el);
          if (style.display === "none" || style.visibility === "hidden") continue;
          const label = `${el.tagName.toLowerCase()}.${[...el.classList].join(".")} "${(el.textContent ?? "").trim().slice(0, 20)}"`;
          const bg = rgb(style.backgroundColor);
          if (bg && bg.a > 0 && !(bg.r === 255 && bg.g === 255 && bg.b === 255)) {
            out.push(`background ${style.backgroundColor} on ${label}`);
          }
          const hasText = [...el.childNodes].some(
            (n) => n.nodeType === Node.TEXT_NODE && n.textContent?.trim()
          );
          const ink = rgb(style.color);
          if (hasText && ink && Math.min(ink.r, ink.g, ink.b) >= 200) {
            out.push(`light text ${style.color} on ${label}`);
          }
          // Yellow (high red+green, low blue) and cyan (low red, high green+blue).
          if (hasText && ink && ((ink.r > 150 && ink.g > 150 && ink.b < 120) || (ink.r < 120 && ink.g > 150 && ink.b > 150))) {
            out.push(`colored text ${style.color} on ${label}`);
          }
        }
        return out;
      });
      await page.emulateMedia({ media: "screen" });
      expect(problems).toEqual([]);
    });
  }
});
