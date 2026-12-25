import { readFileSync, writeFileSync } from "node:fs";

const file = process.argv[2];
if (!file) {
  console.error("usage: node trim-version-info.mjs <installer.exe>");
  process.exit(1);
}

const FIXED_INFO_BYTES = 52;
const HEADER_BYTES = 6;
const exe = readFileSync(file);
const utf16 = (text) => Buffer.from(text, "utf16le");

const rootKey = utf16("VS_VERSION_INFO\0");
const rootKeyAt = exe.indexOf(rootKey);
if (rootKeyAt < 0 || exe.indexOf(rootKey, rootKeyAt + 1) >= 0) {
  console.error(`${file} needs exactly one version resource`);
  process.exit(1);
}
const root = rootKeyAt - HEADER_BYTES;
const align = (at) => root + ((at - root + 3) & ~3);

function block(at) {
  let keyEnd = at + HEADER_BYTES;
  while (exe.readUInt16LE(keyEnd) !== 0) keyEnd += 2;
  return {
    at,
    end: at + exe.readUInt16LE(at),
    key: exe.toString("utf16le", at + HEADER_BYTES, keyEnd),
    valueAt: align(keyEnd + 2),
  };
}

function childrenOf(parent, from = parent.valueAt) {
  const found = [];
  for (let at = align(from); at < parent.end;) {
    const child = block(at);
    if (child.end <= at || child.end > parent.end) throw new Error(`broken version resource at ${at}`);
    found.push(child);
    at = align(child.end);
  }
  return found;
}

function trim(entry) {
  const valueChars = exe.readUInt16LE(entry.at + 2);
  const valueEnd = entry.valueAt + valueChars * 2;
  if (valueEnd > entry.end) throw new Error(`broken version value ${entry.key}`);
  const value = exe.toString("utf16le", entry.valueAt, valueEnd).replace(/\0+$/, "").trimEnd();
  exe.fill(0, entry.valueAt, valueEnd);
  exe.write(value, entry.valueAt, "utf16le");
  exe.writeUInt16LE(Math.min(value.length + 1, valueChars), entry.at + 2);
  return [entry.key, value];
}

const version = block(root);
const strings = childrenOf(version, version.valueAt + FIXED_INFO_BYTES)
  .filter((info) => info.key === "StringFileInfo")
  .flatMap((info) => childrenOf(info))
  .flatMap((table) => childrenOf(table));
const values = Object.fromEntries(strings.map(trim));
if (!values.ProductName || !values.ProductVersion)
  throw new Error("the version resource has no product name or version");

writeFileSync(file, exe);
console.log(`Version info: ${values.ProductName} ${values.ProductVersion}`);
