/**
 * Dashboard Content Compression Utilities
 *
 * Provides gzip compression for dashboard content to reduce storage size
 * and improve network transfer performance for large dashboards.
 *
 * Uses the native Compression Streams API (supported in modern browsers)
 * with a fallback for unsupported environments.
 */

/**
 * Check if Compression Streams API is available
 */
export function isCompressionSupported(): boolean {
  return (
    typeof CompressionStream !== 'undefined' &&
    typeof DecompressionStream !== 'undefined'
  );
}

/**
 * Compress a string to gzip format using Compression Streams API
 * Returns base64-encoded compressed data
 */
export async function compressGzip(data: string): Promise<string> {
  if (!isCompressionSupported()) {
    // Return uncompressed if API not available
    console.warn('Compression Streams API not supported, skipping compression');
    return data;
  }

  const encoder = new TextEncoder();
  const inputBytes = encoder.encode(data);

  // Create a readable stream from the input
  const inputStream = new ReadableStream({
    start(controller) {
      controller.enqueue(inputBytes);
      controller.close();
    },
  });

  // Pipe through gzip compression
  const compressedStream = inputStream.pipeThrough(new CompressionStream('gzip'));

  // Read the compressed output
  const reader = compressedStream.getReader();
  const chunks: Uint8Array[] = [];

  // eslint-disable-next-line no-constant-condition
  while (true) {
    const { done, value } = await reader.read();
    if (done) break;
    chunks.push(value);
  }

  // Combine chunks
  const totalLength = chunks.reduce((acc, chunk) => acc + chunk.length, 0);
  const result = new Uint8Array(totalLength);
  let offset = 0;
  for (const chunk of chunks) {
    result.set(chunk, offset);
    offset += chunk.length;
  }

  // Convert to base64
  return btoa(String.fromCharCode(...result));
}

/**
 * Decompress gzip data from base64-encoded string
 */
export async function decompressGzip(base64Data: string): Promise<string> {
  if (!isCompressionSupported()) {
    // Assume uncompressed if API not available
    return base64Data;
  }

  // Decode base64 to bytes
  const binaryString = atob(base64Data);
  const bytes = new Uint8Array(binaryString.length);
  for (let i = 0; i < binaryString.length; i++) {
    bytes[i] = binaryString.charCodeAt(i);
  }

  // Create a readable stream from the compressed data
  const inputStream = new ReadableStream({
    start(controller) {
      controller.enqueue(bytes);
      controller.close();
    },
  });

  // Pipe through gzip decompression
  const decompressedStream = inputStream.pipeThrough(new DecompressionStream('gzip'));

  // Read the decompressed output
  const reader = decompressedStream.getReader();
  const chunks: Uint8Array[] = [];

  // eslint-disable-next-line no-constant-condition
  while (true) {
    const { done, value } = await reader.read();
    if (done) break;
    chunks.push(value);
  }

  // Combine chunks
  const totalLength = chunks.reduce((acc, chunk) => acc + chunk.length, 0);
  const result = new Uint8Array(totalLength);
  let offset = 0;
  for (const chunk of chunks) {
    result.set(chunk, offset);
    offset += chunk.length;
  }

  // Decode to string
  const decoder = new TextDecoder();
  return decoder.decode(result);
}

/**
 * Compress dashboard content object to base64-encoded gzip
 */
export async function compressDashboardContent<T>(content: T): Promise<string> {
  const json = JSON.stringify(content);
  return compressGzip(json);
}

/**
 * Decompress base64-encoded gzip to dashboard content object
 */
export async function decompressDashboardContent<T>(compressed: string): Promise<T> {
  const json = await decompressGzip(compressed);
  return JSON.parse(json);
}

/**
 * Calculate compression ratio (for debugging/monitoring)
 */
export async function getCompressionRatio(data: string): Promise<number> {
  const compressed = await compressGzip(data);
  const originalSize = new TextEncoder().encode(data).length;
  const compressedSize = atob(compressed).length;
  return compressedSize / originalSize;
}

/**
 * Check if data looks like compressed content (base64-encoded gzip)
 * Gzip magic bytes: 0x1f 0x8b
 */
export function isCompressedContent(data: string): boolean {
  try {
    // Check if it's valid base64
    const decoded = atob(data);
    // Check for gzip magic bytes
    return decoded.charCodeAt(0) === 0x1f && decoded.charCodeAt(1) === 0x8b;
  } catch {
    return false;
  }
}

/**
 * Smart decompress - handles both compressed and uncompressed content
 */
export async function smartDecompress<T>(data: string | T): Promise<T> {
  // If it's not a string, return as-is (already parsed)
  if (typeof data !== 'string') {
    return data;
  }

  // Check if it's compressed
  if (isCompressedContent(data)) {
    return decompressDashboardContent<T>(data);
  }

  // Try to parse as JSON (uncompressed)
  try {
    return JSON.parse(data);
  } catch {
    // Return as-is if not JSON
    return data as unknown as T;
  }
}

/**
 * Compression threshold in bytes - only compress if content exceeds this size
 */
export const COMPRESSION_THRESHOLD = 10 * 1024; // 10KB

/**
 * Smart compress - only compress if content exceeds threshold
 */
export async function smartCompress<T>(content: T): Promise<string | T> {
  const json = JSON.stringify(content);
  const size = new TextEncoder().encode(json).length;

  // Skip compression for small content
  if (size < COMPRESSION_THRESHOLD) {
    return content;
  }

  // Check if compression is supported
  if (!isCompressionSupported()) {
    return content;
  }

  // Compress
  const compressed = await compressGzip(json);

  // Only use compressed if it's actually smaller
  if (compressed.length < json.length) {
    return compressed;
  }

  return content;
}
