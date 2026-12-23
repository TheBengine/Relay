const lines: Array<string> = [];
export const log = (line: string) => void lines.push(line);
export const take_log = () => lines.splice(0).join('\n');
