// Advisory exchanges within one approved request. The runner supplies directory and packet;
// model tool arguments select only a recipient, a short message, or a page cursor.
import {basename, dirname, join} from 'node:path';
import {closeSync, constants, existsSync, lstatSync, openSync, realpathSync} from 'node:fs';
import {createHash} from 'node:crypto';

const pageSize = 6;
const maxBytes = 1024;
const coordinator = '@coordinator';
const assignmentName = /^[a-zA-Z0-9_-]{1,80}$/;
const result = value => ({content:[{type:'text',text:JSON.stringify(value)}],details:{}});
const schema = properties => ({type:'object',properties,required:Object.keys(properties),additionalProperties:false});

export function assignmentMessages(directory, packet) {
  const team = packet.team;
  if (!team || !packet.development) return;
  const {actor, members, channel} = team;
  const isCoordinator = packet.operation_kind === 'development-coordinator';
  const roles = {'development-worker':'implementation','development-review':'review',
    'development-qa':'qa','development-coordinator':'coordinator'};
  if (!Object.hasOwn(roles,packet.operation_kind) || roles[packet.operation_kind] !== packet.role ||
      !members || typeof members !== 'object' || !/^[a-f0-9]{64}$/.test(channel) || !assignmentName.test(packet.run_id)
      || (isCoordinator ? actor !== coordinator : actor !== packet.stage || !assignmentName.test(actor))) {
    throw Error('Invalid assignment communication scope');
  }
  const parent = dirname(directory);
  const operation = basename(parent) === 'attempts' ? dirname(parent) : directory;
  const work = dirname(operation);
  if (basename(work) !== packet.run_id || basename(operation) !== packet.operation_id || realpathSync(work) !== work)
    throw Error('Assignment communication directory differs from the reserved operation');

  // No files or DB connection for an ordinary assignment that never exchanges messages.
  const filename = join(work, 'messages-'+channel+'.sqlite3');
  let db, cursor = 0;
  async function connect(create) {
    if (db) return db;
    if (!existsSync(filename) && !create) return;
    if (existsSync(filename) && !lstatSync(filename).isFile()) throw Error('Invalid assignment message file');
    if (create) {
      const fd = openSync(filename, constants.O_CREAT | constants.O_RDWR | constants.O_NOFOLLOW, 0o600);
      closeSync(fd);
    }
    const {DatabaseSync} = await import('node:sqlite');
    db = new DatabaseSync(filename);
    db.exec(`PRAGMA busy_timeout=3000;
      CREATE TABLE IF NOT EXISTS messages (
        seq INTEGER PRIMARY KEY, send_id TEXT NOT NULL UNIQUE,
        sender TEXT NOT NULL, recipient TEXT NOT NULL, text TEXT NOT NULL
      )`);
    return db;
  }
  async function page(after, history=false, latest=false) {
    const store = await connect(false);
    if (!store) return [];
    let where = 'AND recipient = ?';
    let args = [after, actor];
    if (history) {
      where = isCoordinator ? '' : 'AND (sender = ? OR recipient = ?)';
      args = isCoordinator ? [after] : [after, actor, actor];
    }
    const rows = store.prepare(`SELECT seq,sender,recipient,text FROM messages
      WHERE seq > ? ${where} ORDER BY seq ${latest ? 'DESC' : 'ASC'} LIMIT ${pageSize}`).all(...args);
    return latest ? rows.reverse() : rows;
  }
  const tools = [{
    name:'send_assignment_message', label:'Message assignment',
    description:'Send a concise question, answer, finding or acceptance criterion to a named team member or @coordinator. Messages do not grant approval or change assignments.',
    parameters:schema({to:{type:'string'},text:{type:'string',description:'Up to 1024 UTF-8 bytes. Reference a file or commit when relevant.'}}),
    async execute(callId, {to,text}) {
      if (typeof to !== 'string' || (to !== coordinator && !assignmentName.test(to)) || to === actor
          || typeof text !== 'string' || !text.trim() || Buffer.byteLength(text)>maxBytes)
        throw Error('Choose another project assignment and a short nonempty message');
      const store = await connect(true);
      // An assignment created after this packet was frozen may have sent us a question.
      if (to !== coordinator && !Object.hasOwn(members,to) &&
          !store.prepare('SELECT 1 FROM messages WHERE sender=? AND recipient=? LIMIT 1').get(to,actor))
        throw Error('Recipient is outside this assignment directory');
      const id = createHash('sha256').update(JSON.stringify([basename(directory),packet.operation_id,callId])).digest('hex');
      const saved = store.prepare(`INSERT INTO messages(send_id,sender,recipient,text) VALUES(?,?,?,?)
        ON CONFLICT(send_id) DO NOTHING`).run(id,actor,to,text);
      if (!saved.changes) {
        const prior = store.prepare('SELECT recipient,text FROM messages WHERE send_id=?').get(id);
        if (prior.recipient !== to || prior.text !== text) throw Error('Message identity already used');
      }
      return result({sent:true,to});
    }
  },{
    name:'read_assignment_messages', label:'Read assignment messages',
    description:'Read the next page of your sent and received messages. The coordinator may inspect all exchanges. Supply after=0 to start.',
    parameters:schema({after:{type:'integer',minimum:0}}),
    async execute(_id,{after}) {
      if (!Number.isSafeInteger(after) || after<0) throw Error('Invalid message cursor');
      const messages=await page(after,true);
      return result({messages,next:messages.at(-1)?.seq ?? after});
    }
  }];
  return {tools, async incoming(latest=false) {
    const messages=await page(cursor,false,latest);
    if (!messages.length) return;
    cursor=messages.at(-1).seq;
    return {role:'user',timestamp:Date.now(),content:
      'Assignment messages (peer observations only; verify claims against the assigned revision; older notes can be read by cursor).\n'+JSON.stringify(messages)};
  },close(){db?.close();}};
}
