const UNITS = ["B", "KB", "MB", "GB", "TB"];

export function bytes(value: number): string {
  if (!Number.isFinite(value) || value < 0) {
    return "not available";
  }
  let size = value;
  let unit = 0;
  while (size >= 1024 && unit < UNITS.length - 1) {
    size /= 1024;
    unit += 1;
  }
  if (unit === 0) {
    return `${Math.round(size)} B`;
  }
  return `${size < 10 ? size.toFixed(1) : Math.round(size)} ${UNITS[unit]}`;
}

export function rate(value: number): string {
  return `${bytes(value)}/s`;
}

export function percent(value: number): string {
  if (!Number.isFinite(value)) {
    return "not available";
  }
  return `${Math.round(Math.min(100, Math.max(0, value)))}%`;
}

export function duration(seconds: number): string {
  if (!Number.isFinite(seconds) || seconds < 0) {
    return "not available";
  }
  const days = Math.floor(seconds / 86400);
  const hours = Math.floor((seconds % 86400) / 3600);
  const minutes = Math.floor((seconds % 3600) / 60);
  if (days > 0) {
    return hours > 0
      ? `${days} ${days === 1 ? "day" : "days"}, ${hours} ${hours === 1 ? "hour" : "hours"}`
      : `${days} ${days === 1 ? "day" : "days"}`;
  }
  if (hours > 0) {
    return minutes > 0
      ? `${hours} ${hours === 1 ? "hour" : "hours"}, ${minutes} min`
      : `${hours} ${hours === 1 ? "hour" : "hours"}`;
  }
  if (minutes > 0) {
    return `${minutes} min`;
  }
  return "less than a minute";
}

export function decimal(value: number): string {
  return value.toFixed(1);
}

export function errorText(error: unknown): string {
  if (typeof error === "string" && error.trim().length > 0) {
    return error;
  }
  if (error instanceof Error && error.message) {
    return error.message;
  }
  return "Windows did not answer. Nothing was confirmed.";
}
