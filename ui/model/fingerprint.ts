const CYRB53_SEED_A = 0xdeadbeef;
const CYRB53_SEED_B = 0x41c6ce57;
const CYRB53_MIX_A = 2654435761;
const CYRB53_MIX_B = 1597334677;
const CYRB53_FINAL_A = 2246822507;
const CYRB53_FINAL_B = 3266489909;
const TWO_TO_THE_32 = 4294967296;
const LOW_21_BITS = 2097151;

export function fingerprintOf(text: string): string {
  let a = CYRB53_SEED_A;
  let b = CYRB53_SEED_B;
  for (let at = 0; at < text.length; at += 1) {
    const unit = text.charCodeAt(at);
    a = Math.imul(a ^ unit, CYRB53_MIX_A);
    b = Math.imul(b ^ unit, CYRB53_MIX_B);
  }
  a = Math.imul(a ^ (a >>> 16), CYRB53_FINAL_A) ^ Math.imul(b ^ (b >>> 13), CYRB53_FINAL_B);
  b = Math.imul(b ^ (b >>> 16), CYRB53_FINAL_A) ^ Math.imul(a ^ (a >>> 13), CYRB53_FINAL_B);
  return (TWO_TO_THE_32 * (LOW_21_BITS & b) + (a >>> 0)).toString(36);
}
