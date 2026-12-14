export interface ContactFormState {
  sent?: boolean;
  error?: string;
  fields?: Record<string, string>;
}
