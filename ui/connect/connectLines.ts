export const SERVER_NAME = "saw";

const shellQuoted = (text: string) => `'${text.replaceAll("'", "'\\''")}'`;

export const claudeCodeLine = (helper: string) => `claude mcp add --scope user --transport stdio ${SERVER_NAME} -- ${shellQuoted(helper)}`;

export const configSnippet = (helper: string) => JSON.stringify({ mcpServers: { [SERVER_NAME]: { command: helper } } }, null, 2);
