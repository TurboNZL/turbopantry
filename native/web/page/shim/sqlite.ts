// node:sqlite, as far as the server uses it, on sql.js. The page puts the library in `SQL` before the server starts.
declare const globalThis: { SQL: any };
export class DatabaseSync {
  db = new globalThis.SQL.Database();
  exec(sql: string) { this.db.exec(sql); }
  close() { this.db.close(); }
  prepare(sql: string) {
    const rows = (params: unknown[], all: boolean) => { const s = this.db.prepare(sql); try { s.bind(params); const out: unknown[] = []; while (s.step()) { out.push(s.getAsObject()); if (!all) break; } return out; } finally { s.free(); } };
    return {
      get: (...p: unknown[]) => rows(p, false)[0],
      all: (...p: unknown[]) => rows(p, true),
      run: (...p: unknown[]) => { rows(p, true); const changes = this.db.getRowsModified(); return { changes, lastInsertRowid: this.db.exec('SELECT last_insert_rowid()')[0].values[0][0] }; },
    };
  }
}
