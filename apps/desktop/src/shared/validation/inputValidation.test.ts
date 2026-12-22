import { describe, expect, it } from "vitest";
import {
  validateApiKey,
  validateGithubRepo,
  validateProfileName,
  validateSocialHandle,
} from "./inputValidation";

describe("inputValidation", () => {
  it("blocks Arabic handles, spaces, URLs, and invalid dots before any request", () => {
    const ar = validateSocialHandle("instagram", "سعد");
    expect(ar.ok).toBe(false);
    if (!ar.ok) expect(ar.code).toBe("handle_non_ascii");

    const space = validateSocialHandle("instagram", "saad 99");
    expect(space.ok).toBe(false);
    if (!space.ok) expect(space.code).toBe("handle_contains_spaces");

    const url = validateSocialHandle("instagram", "https://instagram.com/saad");
    expect(url.ok).toBe(false);
    if (!url.ok) expect(url.code).toBe("handle_looks_like_url");

    const dots = validateSocialHandle("instagram", "saad..99");
    expect(dots.ok).toBe(false);
    if (!dots.ok) expect(dots.code).toBe("handle_invalid_dots");
  });

  it("normalizes valid Instagram and TikTok handles", () => {
    const ig = validateSocialHandle("instagram", "  @Saad_99  ");
    expect(ig).toEqual({ ok: true, normalized: "saad_99" });

    const tk = validateSocialHandle("tiktok", "@tk.user_1");
    expect(tk).toEqual({ ok: true, normalized: "tk.user_1" });

    const shortTk = validateSocialHandle("tiktok", "a");
    expect(shortTk.ok).toBe(false);
  });

  it("validates profile names, API keys, and GitHub repo slugs", () => {
    expect(validateProfileName("أ").ok).toBe(false);
    expect(validateProfileName("سعد").ok).toBe(true);

    expect(validateApiKey("short").ok).toBe(false);
    expect(validateApiKey("apify_api_1234567890").ok).toBe(true);

    expect(validateGithubRepo("badrepo").ok).toBe(false);
    expect(validateGithubRepo("saad/ressless").ok).toBe(true);
  });
});
