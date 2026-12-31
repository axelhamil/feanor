import type { ExtensionAPI } from "@earendil-works/pi-coding-agent";

const program = new RegExp(@program@);
const secret = new RegExp(@secret@);

export default function (pi: ExtensionAPI) {
  pi.on("tool_call", async (event, ctx) => {
    const input = JSON.stringify(event.input);
    const command = event.toolName === "bash" ? String(event.input.command) : "";

    if (!program.test(command) && !secret.test(input)) return undefined;

    if (!ctx.hasUI) return { block: true, reason: "This needs the user, and nobody can answer here" };

    const answer = await ctx.ui.select(`The agent wants to run:\n\n  ${command || input}\n\nAllow it?`, ["No", "Yes"]);

    return answer === "Yes" ? undefined : { block: true, reason: "Refused by the user" };
  });
}
