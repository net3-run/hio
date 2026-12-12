/** Wire status values, identical to `hio_api_core::State`. */
export declare const State: Readonly<{
  Ok: 0
  StreamItem: 1
  StreamEnd: 2
  Err: 3
  Captcha: 10
  NeedSignin: 11
  NoPermission: 12
  RateLimit: 13
  MissFunc: 100
  ArgsInvalid: 101
  BatchLimit: 102
  Internal: 103
  MiddlewareErr: 104
}>

/** One value of {@link State}. */
export type StatusCode = (typeof State)[keyof typeof State]

/** Framework rejection carrying the status and the raw payload bytes. */
export declare class StatusError extends Error {
  readonly state: StatusCode
  readonly payload: Uint8Array
  constructor(state: StatusCode, payload: Uint8Array)
}

/** Decodes an icode payload into the generated wire type. */
export type Decoder<T> = (payload: Uint8Array) => T

/** Receives one framework status rejection. */
export type StatusHook = (err: StatusError) => void

/**
 * Asynchronous human-verification handler. It receives the challenge payload
 * and returns either raw token bytes or an unpadded base64url string.
 */
export type CaptchaFn = (
  challenge: Uint8Array
) => Uint8Array | string | Promise<Uint8Array | string>

/** Per-call transport options. */
export interface ReqOpts {
  /**
   * Aborts a queued call, or removes a sent call from its batch and rejects
   * only that caller; the shared request closes when no live caller remains.
   */
  signal?: AbortSignal
  /** Extra request headers merged into the transport request. */
  headers?: HeadersInit
}

/** Batch thresholds, adjustable for tests or unusual deployments. */
export interface BatchCfg {
  maxLen?: number
  maxBytes?: number
}

/** Default maximum number of calls in one batch. */
export declare let MAX_BATCH_LEN: number
/** Default maximum argument bytes in one batch. */
export declare let MAX_BATCH_BYTES: number

/** Sets a base URL or path prefix joined in front of every route. */
export declare function setBase(base: string | null | undefined): void

/** Registers the captcha handler; each captcha frame calls it separately. */
export declare function setCaptcha(fn: CaptchaFn | null): void

/**
 * Registers the hook of one framework status, replacing the previous hook.
 * Pass `null` to clear it. Returns an unsubscribe function.
 */
export declare function onStatus(
  code: StatusCode,
  fn: StatusHook | null
): () => void

/** Replaces the batch thresholds. */
export declare function setBatchCfg(cfg: BatchCfg): void

/**
 * Calls one function and resolves with the decoded result.
 * Concurrent calls to the same route with the same transport headers share
 * one PUT inside a microtask.
 */
export declare function req<T>(
  route: string,
  funcId: number,
  argBytes: Uint8Array,
  okDec: Decoder<T>,
  errDec: Decoder<unknown>,
  opts?: ReqOpts
): Promise<T>

/**
 * Starts one server-streaming call and returns an async iterable of decoded
 * items. Breaking the iteration or aborting `opts.signal` cancels the request.
 */
export declare function stream<T>(
  route: string,
  funcId: number,
  argBytes: Uint8Array,
  itemDec: Decoder<T>,
  errDec: Decoder<unknown>,
  opts?: ReqOpts
): AsyncIterable<T>
