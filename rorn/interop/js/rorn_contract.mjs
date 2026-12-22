export const RORN_STATUS = Object.freeze({
  RORN_OK: 0,
  RORN_ERR_RIR_TRUNCATED: 1,
  RORN_ERR_SHARD_CRC: 2,
  RORN_ERR_MEM_BUDGET: 3,
  RORN_FALLBACK_NATIVE_BRIDGE: 4,
});

export const RORN_ANDROID_ABIS = Object.freeze([
  "arm64-v8a",
  "armeabi-v7a",
  "x86",
  "x86_64",
]);

export function verifyRirHeader(bytes) {
  if (!(bytes instanceof Uint8Array) || bytes.length < 8) {
    return RORN_STATUS.RORN_ERR_RIR_TRUNCATED;
  }
  if (
    bytes[0] !== 0x52 ||
    bytes[1] !== 0x4f ||
    bytes[2] !== 0x52 ||
    bytes[3] !== 0x49
  ) {
    return RORN_STATUS.RORN_ERR_RIR_TRUNCATED;
  }
  const version = bytes[4] | (bytes[5] << 8);
  const flags = bytes[6] | (bytes[7] << 8);
  if (version !== 1 || flags > 1) {
    return RORN_STATUS.RORN_ERR_RIR_TRUNCATED;
  }
  return RORN_STATUS.RORN_OK;
}

function crc32(payload) {
  let crc = 0xffffffff;
  for (const byte of payload) {
    crc ^= byte;
    for (let bit = 0; bit < 8; bit += 1) {
      crc = (crc & 1) !== 0
        ? (crc >>> 1) ^ 0xedb88320
        : crc >>> 1;
    }
  }
  return (crc ^ 0xffffffff) >>> 0;
}

export function checkShardAppend(bytes, maxBudgetBytes) {
  if (!(bytes instanceof Uint8Array) || bytes.length < 28) {
    return RORN_STATUS.RORN_ERR_SHARD_CRC;
  }
  if (!Number.isSafeInteger(maxBudgetBytes) || maxBudgetBytes < 0) {
    return RORN_STATUS.RORN_ERR_MEM_BUDGET;
  }
  if (bytes.length > maxBudgetBytes) {
    return RORN_STATUS.RORN_ERR_MEM_BUDGET;
  }
  if (
    bytes[0] !== 0x52 ||
    bytes[1] !== 0x53 ||
    bytes[2] !== 0x48 ||
    bytes[3] !== 0x44
  ) {
    return RORN_STATUS.RORN_ERR_SHARD_CRC;
  }
  const view = new DataView(
    bytes.buffer,
    bytes.byteOffset,
    bytes.byteLength,
  );
  if (view.getUint16(4, true) !== 1) {
    return RORN_STATUS.RORN_ERR_SHARD_CRC;
  }
  if (![1, 2, 3].includes(bytes[6])) {
    return RORN_STATUS.RORN_ERR_SHARD_CRC;
  }
  const payloadLen = view.getUint32(16, true) +
    0x100000000 * view.getUint32(20, true);
  if (payloadLen > Number.MAX_SAFE_INTEGER ||
      28 + payloadLen !== bytes.length) {
    return RORN_STATUS.RORN_ERR_SHARD_CRC;
  }
  if ((bytes[7] & 1) !== 0) {
    const expected = view.getUint32(24, true);
    const actual = crc32(bytes.subarray(28));
    if (actual !== expected) {
      return RORN_STATUS.RORN_ERR_SHARD_CRC;
    }
  }
  return RORN_STATUS.RORN_OK;
}
