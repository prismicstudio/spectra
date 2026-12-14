// Builds the updater manifest (`latest.json`) for a draft GitHub Release from
// the signatures the platform builds uploaded, and attaches it to the release.
// It runs once, after every build has finished, so parallel builds never race
// to write the manifest. A missing platform fails the run, which keeps the
// release a draft.
//
// Usage (CI): GH_TOKEN, GITHUB_REPOSITORY, RELEASE_ID and TAG set, then
//   bun scripts/updater-manifest.ts

export type Asset = { id: number; name: string }

export type Manifest = {
  version: string
  notes: string
  pub_date: string
  platforms: Record<string, { signature: string; url: string }>
}

/** Which updater targets an updater bundle serves, by its file name. */
const TARGETS: { suffix: string; targets: string[] }[] = [
  { suffix: "-setup.exe", targets: ["windows-x86_64", "windows-x86_64-nsis"] },
  {
    suffix: ".AppImage",
    targets: ["linux-x86_64", "linux-x86_64-appimage"],
  },
  {
    // The universal build serves both Mac architectures.
    suffix: ".app.tar.gz",
    targets: [
      "darwin-aarch64",
      "darwin-x86_64",
      "darwin-aarch64-app",
      "darwin-x86_64-app",
    ],
  },
]

/**
 * The release notes for the update prompt: the generated changelog, without
 * the download instructions above it.
 */
export function releaseNotes(body: string): string {
  const start = body.indexOf("## What's Changed")
  return (start === -1 ? body : body.slice(start)).trim()
}

/**
 * The manifest for `tag`. `signatures` maps a `.sig` asset's name to its
 * contents. Throws when a platform has no signed updater bundle.
 */
export function buildManifest({
  repository,
  tag,
  body,
  assets,
  signatures,
  pubDate,
}: {
  repository: string
  tag: string
  body: string
  assets: Asset[]
  signatures: Map<string, string>
  pubDate: Date
}): Manifest {
  const platforms: Manifest["platforms"] = {}
  for (const { suffix, targets } of TARGETS) {
    const bundle = assets.find((a) => a.name.endsWith(suffix))
    const signature = bundle && signatures.get(`${bundle.name}.sig`)
    if (!bundle || signature === undefined) {
      throw new Error(`No signed updater bundle ending in "${suffix}"`)
    }
    // The tag URL is the one the release has once it is published.
    const url = `https://github.com/${repository}/releases/download/${tag}/${bundle.name}`
    for (const target of targets) platforms[target] = { signature, url }
  }
  return {
    version: tag.replace(/^v/, ""),
    notes: releaseNotes(body),
    pub_date: pubDate.toISOString(),
    platforms,
  }
}

async function main() {
  const { GH_TOKEN, GITHUB_REPOSITORY, RELEASE_ID, TAG } = process.env
  if (!GH_TOKEN || !GITHUB_REPOSITORY || !RELEASE_ID || !TAG) {
    throw new Error("Set GH_TOKEN, GITHUB_REPOSITORY, RELEASE_ID and TAG")
  }
  const api = `https://api.github.com/repos/${GITHUB_REPOSITORY}`
  const headers = {
    authorization: `Bearer ${GH_TOKEN}`,
    "x-github-api-version": "2022-11-28",
  }
  async function request(url: string, init: RequestInit = {}) {
    const response = await fetch(url, {
      ...init,
      headers: { ...headers, ...init.headers },
    })
    if (!response.ok) {
      throw new Error(`${init.method ?? "GET"} ${url}: ${response.status}`)
    }
    return response
  }

  const release = (await (
    await request(`${api}/releases/${RELEASE_ID}`)
  ).json()) as { body: string | null }
  const assets = (await (
    await request(`${api}/releases/${RELEASE_ID}/assets?per_page=100`)
  ).json()) as Asset[]

  const signatures = new Map<string, string>()
  for (const asset of assets.filter((a) => a.name.endsWith(".sig"))) {
    const response = await request(`${api}/releases/assets/${asset.id}`, {
      headers: { accept: "application/octet-stream" },
    })
    signatures.set(asset.name, (await response.text()).trim())
  }

  const manifest = buildManifest({
    repository: GITHUB_REPOSITORY,
    tag: TAG,
    body: release.body ?? "",
    assets,
    signatures,
    pubDate: new Date(),
  })

  // A re-run replaces the manifest of the previous attempt.
  for (const old of assets.filter((a) => a.name === "latest.json")) {
    await request(`${api}/releases/assets/${old.id}`, { method: "DELETE" })
  }
  await request(
    `https://uploads.github.com/repos/${GITHUB_REPOSITORY}/releases/${RELEASE_ID}/assets?name=latest.json`,
    {
      method: "POST",
      headers: { "content-type": "application/json" },
      body: JSON.stringify(manifest, null, 2),
    }
  )
  console.log(
    `Attached latest.json for ${manifest.version}: ${Object.keys(manifest.platforms).join(", ")}`
  )
}

if (import.meta.main) await main()
