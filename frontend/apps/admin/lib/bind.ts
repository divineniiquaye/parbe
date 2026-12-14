export function bindFirst<First, Rest extends unknown[], Result>(
  action: (first: First, ...rest: Rest) => Result,
  first: First,
): (...rest: Rest) => Result {
  return action.bind(null, first);
}
