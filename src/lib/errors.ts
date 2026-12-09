import type { ErrorPayload } from "./bindings";

export function isErrorPayload(err: unknown): err is ErrorPayload {
  return (
    typeof err === "object" &&
    err !== null &&
    "code" in err &&
    "message" in err &&
    typeof (err as ErrorPayload).message === "string"
  );
}

export function getErrorMessage(err: unknown, fallback: string): string {
  if (isErrorPayload(err)) {
    return err.message;
  }
  if (err instanceof Error && err.message.trim().length > 0) {
    return err.message;
  }
  return fallback;
}
