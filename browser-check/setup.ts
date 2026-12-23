import { request, type FullConfig } from "@playwright/test";

/** Signs in once through the API; the walks start from this session. */
export default async function signIn(config: FullConfig) {
  const { baseURL, storageState } = config.projects[0]!.use;
  const username = process.env.FPT_USERNAME;
  const password = process.env.FPT_PASSWORD;
  if (!username || !password)
    throw new Error("FPT_USERNAME and FPT_PASSWORD are not set");
  const context = await request.newContext({ baseURL });
  const response = await context.post("/api/auth/login", {
    data: { username, password },
  });
  if (!response.ok())
    throw new Error(`sign-in: ${response.status()} ${await response.text()}`);
  await context.storageState({ path: storageState as string });
  await context.dispose();
}
