import { readFileSync } from "node:fs";
import { join } from "node:path";
export async function circulateInBrowser(
  portfolio,
  url,
  browser,
  expectedTerms,
) {
  const page = await browser.newPage();
  page.setDefaultTimeout(150000);
  const key = (role) =>
    readFileSync(join(portfolio, "credentials", role), "utf8");
  await page.goto(url);
  await page.getByLabel("Role credential").fill(key("estate_agent"));
  const button = (name) => page.getByRole("button", { name, exact: true });
  await button("Open workspace").click();
  await page.getByRole("heading", { name: "Sales portfolio" }).waitFor();
  await button("Check survey proposal").click();
  await page.getByText(expectedTerms).waitFor();
  await button("Request both client decisions").click();
  console.log(
    await page.getByText(/Client decisions requested · local-/).innerText(),
  );
  return page;
}
