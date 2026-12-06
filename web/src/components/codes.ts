export const SHARE_CODES = ["S1", "S2", "S3", "S4"];
const NINE = [1, 2, 3, 4, 5, 6, 7, 8, 9];
export const PUBLISH_CODES = NINE.map((n) => `A${n}`).concat(NINE.map((n) => `B${n}`));
