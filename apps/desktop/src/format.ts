/** Display only: integer micrometres to "N.NNN m". Never used for arithmetic. */
export function formatMetres(um: number): string {
  if (!Number.isSafeInteger(um)) {
    throw new RangeError(`length must be an integer number of micrometres, got ${um}`);
  }
  return (um / 1e6).toFixed(3) + " m";
}
