import { describe, expect, test } from "bun:test"

import { buildManifest, releaseNotes } from "./updater-manifest"

const assets = [
  "Spectra-1.2.0-windows-x64-setup.exe",
  "Spectra-1.2.0-windows-x64-setup.exe.sig",
  "Spectra-1.2.0-windows-x64-portable.exe",
  "Spectra-1.2.0-linux-amd64.AppImage",
  "Spectra-1.2.0-linux-amd64.AppImage.sig",
  "Spectra-1.2.0-linux-amd64.deb",
  "Spectra-1.2.0-linux-amd64.deb.sig",
  "Spectra-1.2.0-darwin-universal.dmg",
  "Spectra-1.2.0-darwin-universal.app.tar.gz",
  "Spectra-1.2.0-darwin-universal.app.tar.gz.sig",
].map((name, id) => ({ id, name }))

const signatures = new Map(
  assets
    .filter((a) => a.name.endsWith(".sig"))
    .map((a) => [a.name, `signature of ${a.name.slice(0, -4)}`])
)

const input = {
  repository: "prismicstudio/spectra",
  tag: "v1.2.0",
  body: "Download below.\n\n## What's Changed\n* fix: something\n",
  assets,
  signatures,
  pubDate: new Date("2026-12-14T12:00:00Z"),
}

describe("buildManifest", () => {
  test("points every platform at its signed updater bundle", () => {
    const manifest = buildManifest(input)

    expect(manifest.version).toBe("1.2.0")
    expect(manifest.pub_date).toBe("2026-12-14T12:00:00.000Z")
    const base =
      "https://github.com/prismicstudio/spectra/releases/download/v1.2.0"
    expect(manifest.platforms["windows-x86_64"]).toEqual({
      signature: "signature of Spectra-1.2.0-windows-x64-setup.exe",
      url: `${base}/Spectra-1.2.0-windows-x64-setup.exe`,
    })
    expect(manifest.platforms["linux-x86_64"]?.url).toBe(
      `${base}/Spectra-1.2.0-linux-amd64.AppImage`
    )
    for (const target of ["darwin-aarch64", "darwin-x86_64"]) {
      expect(manifest.platforms[target]?.url).toBe(
        `${base}/Spectra-1.2.0-darwin-universal.app.tar.gz`
      )
    }
  })

  test("never offers the .deb package or the portable executable", () => {
    const urls = Object.values(buildManifest(input).platforms).map((p) => p.url)

    expect(urls.some((url) => url.endsWith(".deb"))).toBe(false)
    expect(urls.some((url) => url.endsWith("portable.exe"))).toBe(false)
  })

  test("fails when a platform's signature is missing", () => {
    const unsigned = new Map(signatures)
    unsigned.delete("Spectra-1.2.0-linux-amd64.AppImage.sig")

    expect(() => buildManifest({ ...input, signatures: unsigned })).toThrow(
      ".AppImage"
    )
  })
})

describe("releaseNotes", () => {
  test("keeps the changelog without the download instructions", () => {
    expect(releaseNotes(input.body)).toBe("## What's Changed\n* fix: something")
  })

  test("keeps a body without a changelog whole", () => {
    expect(releaseNotes("  Just notes.\n")).toBe("Just notes.")
  })
})
