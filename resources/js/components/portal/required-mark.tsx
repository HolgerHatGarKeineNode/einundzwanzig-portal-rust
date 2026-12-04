/**
 * The one required marker: a plain asterisk after the label, as the labels that write `Stadt *` show it. Flux's
 * string `badge="*"` drew a grey chip instead, so one form had two markers. A non-string badge renders bare.
 */
export const requiredMark = <span className="font-normal">*</span>;
