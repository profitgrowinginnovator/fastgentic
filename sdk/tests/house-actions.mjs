import assert from "node:assert/strict";

// The only way into an offered task is the current participant's action section.
export async function offeredAction(page, label) {
  const section = page.getByRole("region", { name: "Your actions" });
  const action = section.getByRole("button", { name: label, exact: true });
  await action.waitFor();
  assert.equal(
    await page.getByRole("button", { name: label, exact: true }).count(),
    1,
  );
  const summary = await page
    .getByText("Matter summary", { exact: true })
    .boundingBox();
  const card = await section.boundingBox();
  assert.ok(summary && card && card.y >= summary.y + summary.height);
  return action;
}
