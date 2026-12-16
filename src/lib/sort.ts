const AZ_ALPHABET = "abcçdeəfgğhxıijkqlmnoöprsştuüvyz";

export function foldKey(input: string): string {
  const display = input.trim().split(/\s+/).join(" ");
  let out = "";
  for (const ch of display) {
    if (ch === "İ" || ch === "I" || ch === "ı" || ch === "i") {
      out += "i";
    } else if (ch === "\u0307") {
      continue;
    } else {
      out += ch.toLowerCase();
    }
  }
  return out;
}

function charRank(ch: string): [number, number] {
  const lower = ch.toLowerCase();
  if (lower >= "0" && lower <= "9") {
    return [0, lower.charCodeAt(0)];
  }
  const pos = AZ_ALPHABET.indexOf(lower);
  if (pos >= 0) {
    return [1, pos];
  }
  return [2, lower.codePointAt(0) ?? 0];
}

export function azCompare(a: string, b: string): number {
  const left = Array.from(a);
  const right = Array.from(b);
  const length = Math.max(left.length, right.length);
  for (let index = 0; index < length; index += 1) {
    if (index >= left.length) {
      return -1;
    }
    if (index >= right.length) {
      return 1;
    }
    const [rankA, codeA] = charRank(left[index]);
    const [rankB, codeB] = charRank(right[index]);
    if (rankA !== rankB) {
      return rankA - rankB;
    }
    if (codeA !== codeB) {
      return codeA - codeB;
    }
  }
  return 0;
}
