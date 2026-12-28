// A tiny stand-in for Gmail's IMAP server: any of `users`, all seeing one inbox, over plain TCP on loopback.
import { createServer } from 'node:net';

export function fakeGmail(users, pass) {
  const mails = [], sockets = new Set(), log = [];
  let uid = 100;
  const server = createServer(s => {
    sockets.add(s); s.on('close', () => sockets.delete(s)); s.on('error', () => {});
    s.write('* OK ready\r\n');
    let text = '', idle = null, told = 0;
    s.on('data', d => {
      text += d;
      for (let at; (at = text.indexOf('\r\n')) >= 0;) { const line = text.slice(0, at); text = text.slice(at + 2); command(line); }
    });
    // Mail that came between two commands is reported as soon as IDLE starts, as a real server does.
    s.wake = () => { if (idle && told !== mails.length) { told = mails.length; s.write(`* ${told} EXISTS\r\n`); } };
    function command(line) {
      if (line === 'DONE') { s.write(`${idle} OK idle done\r\n`); idle = null; return; }
      const [, tag, cmd] = line.match(/^(\S+) (.*)$/), ok = (...out) => s.write([...out, `${tag} OK done`, ''].join('\r\n'));
      log.push(cmd.replace(pass, '***'));
      if (cmd.startsWith('LOGIN')) return users.some(u => cmd === `LOGIN "${u}" "${pass}"`) ? ok() : s.write(`${tag} NO [AUTHENTICATIONFAILED] Invalid credentials (Failure)\r\n`);
      if (/^(EXAMINE|UID SEARCH)/.test(cmd)) told = mails.length;
      if (cmd.startsWith('EXAMINE')) return ok(`* ${mails.length} EXISTS`, '* OK [UIDVALIDITY 7] ok', `* OK [UIDNEXT ${uid}] ok`);
      if (cmd.startsWith('UID SEARCH')) return ok(`* SEARCH ${mails.filter(m => !m.read).map(m => m.uid).join(' ')}`.trim());
      if (cmd.startsWith('UID FETCH')) return ok(...cmd.split(' ')[2].split(',').map(u => {
        const i = mails.findIndex(m => m.uid === +u), head = `From: ${mails[i].from}\r\nSubject: ${mails[i].subject}\r\n\r\n`;
        return `* ${i + 1} FETCH (UID ${u} INTERNALDATE "28-Dec-2026 21:02:00 +0700" BODY[HEADER] {${Buffer.byteLength(head)}}\r\n${head})`;
      }));
      if (cmd === 'IDLE') { idle = tag; s.write('+ idling\r\n'); return s.wake(); }
      ok();
    }
  });
  return new Promise(done => server.listen(0, '127.0.0.1', () => done({
    address: `127.0.0.1:${server.address().port}`, log,
    add(from, subject) { mails.push({ uid: uid++, from, subject }); sockets.forEach(s => s.wake()); },
    drop() { sockets.forEach(s => s.destroy()); },
  })));
}
