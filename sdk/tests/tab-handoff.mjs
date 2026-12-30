import assert from "node:assert/strict";

// Keep credentials in memory only. Never include a request or response in errors.
export async function verifyTabs(context, tabs, tickets, origin) {
  const [first, second, third] = [...tabs.values()];
  const post = async (path, token) => {
    const response = await fetch(origin + path, {
      method: "POST",
      headers: {
        Authorization: "Bearer " + token,
        "Content-Type": "application/json",
      },
      redirect: "error",
      body: "{}",
      signal: AbortSignal.timeout(10000),
    });
    await response.body?.cancel();
    return response.status;
  };
  for (const ticket of Object.values(tickets))
    assert.equal(await post("/local-access-token", ticket), 401);

  await context.setOffline(true);
  try {
    assert.equal(
      await second.evaluate(async () => {
        try {
          await fetch("/whoami", { method: "POST", cache: "no-store" });
          return false;
        } catch {
          return true;
        }
      }),
      true,
    );
  } finally {
    await context.setOffline(false);
  }
  const signOut = (page) =>
    page.getByRole("button", { name: "Sign out", exact: true });
  const login = (page) => page.getByPlaceholder("Paste invite code");
  const logout = first.waitForResponse(
    (r) => new URL(r.url()).pathname === "/logout",
  );
  await signOut(first).click();
  const response = await logout;
  assert.equal(response.status(), 200);
  const header = await response.request().headerValue("authorization");
  assert.ok(header?.startsWith("Bearer "));
  assert.equal(await post("/whoami", header.slice(7)), 401);
  await login(first).waitFor();
  await second.reload();
  await login(second).waitFor();
  assert.ok(!new URL(second.url()).hash);
  // A remaining tab must still be able to make an authenticated request.
  const other = third.waitForResponse(
    (r) => new URL(r.url()).pathname === "/logout",
  );
  await signOut(third).click();
  assert.equal((await other).status(), 200);
  await login(third).waitFor();
  console.log(
    "Verified ticket replay refusal, offline return, isolated logout and safe reload",
  );
}
