const result = await Bun.build({
  entrypoints: ["./main.ts"],
  compile: {target:"bun-darwin-arm64", outfile:process.argv[2], autoloadDotenv:false, autoloadBunfig:false},
  plugins: [{
    name: "omit-unused-provider-and-pty",
    setup(builder) {
      builder.onResolve({filter:/^@anthropic-ai\/claude-agent-sdk$/}, args => ({
        path:args.path, namespace:"unavailable-provider",
      }));
      builder.onLoad({filter:/.*/, namespace:"unavailable-provider"}, () => ({
        contents:`export function query() { throw new Error("Claude Agent is unavailable in Seiya Tools"); }`,
        loader:"js",
      }));
      builder.onResolve({filter:/^@opencode\/pty$/}, args => ({path:args.path,namespace:"unavailable-pty"}));
      builder.onLoad({filter:/.*/,namespace:"unavailable-pty"}, () => ({
        contents:"export const binaryPath = undefined;",loader:"js",
      }));
    },
  }],
});
if (!result.success) process.exitCode = 1;
