let handler: (req: unknown, res: unknown) => void;
export const createServer = (h: typeof handler) => { handler = h; return { on() {}, listen() {} }; };
export const handlerOf = () => handler;
export const request = () => { throw new Error('not in a browser'); };
