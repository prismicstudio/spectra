// preinstall guard: Spectra uses Bun as its only package manager (see package.json
// `packageManager`). npm, pnpm and yarn would create a second, divergent lockfile.
const agent = process.env.npm_config_user_agent ?? ""

if (!agent.startsWith("bun/")) {
  const used = agent.split("/")[0] || "an unknown package manager"
  console.error(
    `\nThis project uses Bun. You ran ${used}; run \`bun install\` instead.\n`
  )
  process.exit(1)
}
