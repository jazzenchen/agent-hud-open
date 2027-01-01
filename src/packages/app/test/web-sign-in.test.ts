import { dirname } from "node:path";
import { test } from "node:test";
import assert from "node:assert/strict";
import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { createServer } from "vite";

test("stopping international quota reading hides sign-in but preserves sign-out", async () => {
  const server = await createServer({
    root: dirname(import.meta.dirname),
    configFile: false,
    server: { middlewareMode: true, watch: null, hmr: false },
    optimizeDeps: { noDiscovery: true },
    ssr: { noExternal: [/^@agent-hud\//] },
  });
  try {
    const { AgentWebSignIn } = await server.ssrLoadModule(
      "/src/settings/agents/AgentWebSignIn.tsx",
    );
    const { brandQuota } = await server.ssrLoadModule(
      "/src/settings/brands/agent-items.ts",
    );
    const id = "workbuddy-intl";
    const source = {
      id,
      enabled: true,
      detected: false,
      accountStatus: {
        status: "unavailable",
        notice: null,
        webSignIn: {
          provider: id,
          sites: [
            {
              host: "www.workbuddy.ai",
              name: "WorkBuddy International",
              signedIn: false,
            },
          ],
        },
      },
    };
    const fresh = {
      providers: [source],
      quotas: [],
      billing: [],
      accounts: [],
    };
    const item = brandQuota(fresh, {}, { quota: [id] });
    assert.equal(item?.source, source);
    assert.equal(item?.unread, "nothing");
    assert.equal(item?.billing.length, 0);

    function render(
      level: "off" | "full",
      state: "none" | "saved" | "expired",
      enabled = true,
      provider = "workbuddy-intl",
    ) {
      const signedIn = state !== "none";
      const sites = [{ host: "example.invalid", name: "Site", signedIn }];
      const accountStatus = {
        webSignIn: { provider, sites },
        failure: state === "expired" ? "signedOut" : null,
      };
      return renderToStaticMarkup(
        createElement(AgentWebSignIn, {
          source: {
            id: provider,
            enabled,
            quotaReading: { level },
            accountStatus,
          },
          t: (s: string) => s,
        }),
      );
    }
    assert.equal(render("off", "none"), "");
    for (const html of [
      render("off", "saved"),
      render("off", "expired"),
      render("full", "expired", false),
    ]) {
      assert.match(html, />Sign out</);
      assert.doesNotMatch(html, />Sign in<|sign in again/i);
    }
    assert.match(render("full", "none"), />Sign in</);
    assert.match(render("full", "expired"), />Sign in</);
    assert.match(render("off", "expired", true, "workbuddy"), />Sign in</);
  } finally {
    await server.close();
  }
});
