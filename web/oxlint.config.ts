import createOxlintConfig from "@alexgorbatchev/typescript-ai-policy/oxlint-config";

export default createOxlintConfig({
  jsPlugins: [{ name: "shadcn", specifier: "@alexgorbatchev/shadcn/oxlint" }],
  rules: {
    "shadcn/icon-text": "error",
    "shadcn/no-hand-styling": "error",
  },
  ignorePatterns: ["dist/**", "coverage/**"],
});
