// Numeric reducers shared by the benchmark tools.

/** Median of a non-empty list; an even count averages the two middle items. */
export const median = (li) => {
  const sorted = [...li].sort((a, b) => a - b),
    mid = sorted.length >> 1
  return sorted.length % 2 === 1
    ? sorted[mid]
    : (sorted[mid - 1] + sorted[mid]) / 2
}
