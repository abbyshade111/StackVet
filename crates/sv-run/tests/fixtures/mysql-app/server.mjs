// A small app that cannot start without its MySQL. It runs in a stock Node image with no packages, so it speaks just
// enough of MySQL's own language itself: sign in as MySQL 8 asks by default, over the plain connection the app is given,
// and send a statement. Each request adds a row and answers with how many there are.
import { createHash, constants, publicEncrypt } from "node:crypto";
import { createServer } from "node:http";
import { connect } from "node:net";

const at = new URL(process.env.DATABASE_URL);
const password = Buffer.from(process.env.MYSQL_PASSWORD);
const sha = (...parts) => createHash("sha256").update(Buffer.concat(parts)).digest();
const xor = (a, b) => Buffer.from(a.map((byte, i) => byte ^ b[i % b.length]));

const socket = connect(Number(at.port), at.hostname);
let held = Buffer.alloc(0);
let wake = () => {};
let ended = null;
socket.on("data", (more) => { held = Buffer.concat([held, more]); wake(); });
for (const how of ["error", "close"]) socket.on(how, (e) => { ended = e || new Error("MySQL hung up"); wake(); });

async function packet() {
  for (;;) {
    if (held.length >= 4 && held.length >= 4 + held.readUIntLE(0, 3)) {
      const length = held.readUIntLE(0, 3);
      const got = { number: held[3], body: held.subarray(4, 4 + length) };
      held = held.subarray(4 + length);
      if (got.body[0] === 0xff) throw new Error("MySQL said: " + got.body.subarray(9));
      return got;
    }
    if (ended) throw ended;
    await new Promise((next) => { wake = next; });
  }
}
function send(number, body) {
  const head = Buffer.alloc(4);
  head.writeUIntLE(body.length, 0, 3);
  head[3] = number;
  socket.write(Buffer.concat([head, body]));
}

const hello = await packet();
const past = hello.body.indexOf(0, 1) + 5;
const nonce = Buffer.concat([hello.body.subarray(past, past + 8), hello.body.subarray(past + 27, past + 39)]);
const flags = Buffer.alloc(32);
flags.writeUInt32LE(0x1 | 0x8 | 0x200 | 0x8000 | 0x80000); // its password, its database, and today's way of signing in
flags.writeUInt32LE(1 << 24, 4);
flags[8] = 45;
const text = (s) => Buffer.from(s + "\0");
const proof = xor(sha(password), sha(sha(sha(password)), nonce));
send(1, Buffer.concat([flags, text(process.env.MYSQL_USER), Buffer.from([proof.length]), proof,
  text(at.pathname.slice(1)), text("caching_sha2_password")]));
let said = await packet();
if (said.body[0] === 1 && said.body[1] === 4) {
  // It wants the password itself. Its own public key keeps it from being read on the way.
  send(said.number + 1, Buffer.from([2]));
  const key = await packet();
  const hidden = xor(Buffer.concat([password, Buffer.from([0])]), nonce);
  send(key.number + 1, publicEncrypt(
    { key: key.body.subarray(1).toString(), padding: constants.RSA_PKCS1_OAEP_PADDING }, hidden));
  said = await packet();
}
if (said.body[0] === 1) said = await packet();
if (said.body[0] !== 0) throw new Error("MySQL did not let the app in");

// One statement, and the one value it answers with, if it answers with any.
async function ask(sql) {
  send(0, Buffer.concat([Buffer.from([3]), Buffer.from(sql)]));
  const first = await packet();
  if (first.body[0] === 0) return "";
  while ((await packet()).body[0] !== 0xfe); // what the column is
  const row = await packet();
  while ((await packet()).body[0] !== 0xfe);
  return row.body.subarray(1).toString();
}

await ask("create table visits (id int auto_increment primary key)");
// A trigger is what an account without every right is refused, and an app may add one as it sets itself up.
await ask("create trigger seen before insert on visits for each row set @seen = 1");
let turn = Promise.resolve();
createServer((_, answer) => {
  turn = turn.then(async () => {
    await ask("insert into visits () values ()");
    answer.end("mysql " + (await ask("select count(*) from visits")) + "\n");
  });
}).listen(Number(process.env.PORT), "0.0.0.0");
