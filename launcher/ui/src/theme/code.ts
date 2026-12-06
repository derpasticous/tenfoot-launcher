// Theme codes in the browser, for the mock theme adapter only: the same format
// and messages as crates/core/src/theme/code.rs (docs/contracts.md §2). With a
// daemon, codes are made and read by the Rust code.
//   TVL1-<base64url(raw deflate(JSON))>-<CRC-32 of the JSON, 8 hex>

import type { SkinV1 } from "../core/skin";
import { validateSkin } from "./validate";

export const MAX_CODE_CHARS = 8192;
export const MAX_JSON_BYTES = 32768;

export const CODE_MESSAGES = {
  notACode: "This is not a theme code. Theme codes start with TVL1-.",
  newer: (v: number) => `This theme code is from a newer launcher (version ${v}). Update the launcher to use it.`,
  tooLong: "This theme code is too long.",
  damaged: "This theme code is damaged. Copy it again, all of it.",
  invalid: (problems: string[]) => `This theme cannot be used: ${problems.join("; ")}.`,
};

const CRC_TABLE = (() => {
  const table = new Uint32Array(256);
  for (let n = 0; n < 256; n++) {
    let c = n;
    for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
    table[n] = c >>> 0;
  }
  return table;
})();

export function crc32(bytes: Uint8Array): number {
  let c = 0xffffffff;
  for (const b of bytes) c = CRC_TABLE[(c ^ b) & 0xff] ^ (c >>> 8);
  return (c ^ 0xffffffff) >>> 0;
}

function toBase64Url(bytes: Uint8Array): string {
  let text = "";
  for (const b of bytes) text += String.fromCharCode(b);
  return btoa(text).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
}

function fromBase64Url(text: string): Uint8Array | null {
  if (!/^[A-Za-z0-9_-]*$/.test(text) || text.length % 4 === 1) return null;
  try {
    const raw = atob(text.replace(/-/g, "+").replace(/_/g, "/"));
    return Uint8Array.from(raw, (c) => c.charCodeAt(0));
  } catch {
    return null;
  }
}

/** A code is at most 8 192 characters, so even a worst-case inflate stays a few MB. */
async function pipe(bytes: Uint8Array, stream: CompressionStream | DecompressionStream, limit: number): Promise<Uint8Array | "tooLong"> {
  const out = new Uint8Array(await new Response(new Blob([bytes as BlobPart]).stream().pipeThrough(stream)).arrayBuffer());
  return out.length > limit ? "tooLong" : out;
}

export type CodeResult = { ok: true; skin: SkinV1; packHint?: string } | { ok: false; message: string };

export async function encodeThemeCode(skin: SkinV1): Promise<{ ok: true; code: string } | { ok: false; message: string }> {
  const problems = validateSkin(skin);
  if (problems.length) return { ok: false, message: CODE_MESSAGES.invalid(problems) };
  const json = new TextEncoder().encode(JSON.stringify({ skin }));
  if (json.length > MAX_JSON_BYTES) return { ok: false, message: CODE_MESSAGES.tooLong };
  const packed = await pipe(json, new CompressionStream("deflate-raw"), Number.MAX_SAFE_INTEGER);
  if (packed === "tooLong") return { ok: false, message: CODE_MESSAGES.tooLong };
  const code = `TVL1-${toBase64Url(packed)}-${crc32(json).toString(16).padStart(8, "0")}`;
  return code.length > MAX_CODE_CHARS ? { ok: false, message: CODE_MESSAGES.tooLong } : { ok: true, code };
}

export async function decodeThemeCode(text: string): Promise<CodeResult> {
  const fail = (message: string): CodeResult => ({ ok: false, message });
  if (text.length > MAX_CODE_CHARS * 2) return fail(CODE_MESSAGES.tooLong);
  const code = text.replace(/\s+/g, "");
  const head = /^tvl(\d{1,6})-/i.exec(code);
  if (!head) return fail(CODE_MESSAGES.notACode);
  const version = Number(head[1]);
  if (version > 1) return fail(CODE_MESSAGES.newer(version));
  if (version < 1) return fail(CODE_MESSAGES.notACode);
  if (code.length > MAX_CODE_CHARS) return fail(CODE_MESSAGES.tooLong);
  const rest = code.slice(head[0].length);
  const dash = rest.lastIndexOf("-");
  const sum = rest.slice(dash + 1);
  if (dash < 0 || !/^[0-9a-f]{8}$/i.test(sum)) return fail(CODE_MESSAGES.damaged);
  const packed = fromBase64Url(rest.slice(0, dash));
  if (!packed) return fail(CODE_MESSAGES.damaged);
  let json: Uint8Array | "tooLong";
  try {
    json = await pipe(packed, new DecompressionStream("deflate-raw"), MAX_JSON_BYTES);
  } catch {
    return fail(CODE_MESSAGES.damaged);
  }
  if (json === "tooLong") return fail(CODE_MESSAGES.tooLong);
  if (crc32(json) !== parseInt(sum, 16)) return fail(CODE_MESSAGES.damaged);
  let payload: { skin?: SkinV1; packHint?: string };
  try {
    payload = JSON.parse(new TextDecoder().decode(json));
  } catch {
    return fail(CODE_MESSAGES.damaged);
  }
  const skinVersion = Number(payload?.skin?.version);
  if (skinVersion > 1) return fail(CODE_MESSAGES.newer(skinVersion));
  if (!payload?.skin || typeof payload.skin !== "object") return fail(CODE_MESSAGES.invalid(["the code has no theme in it"]));
  const problems = validateSkin(payload.skin);
  if (problems.length) return fail(CODE_MESSAGES.invalid(problems));
  return { ok: true, skin: payload.skin, packHint: payload.packHint };
}
