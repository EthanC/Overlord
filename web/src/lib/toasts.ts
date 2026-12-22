// Toast notifications, shown by shadcn-svelte's Sonner `Toaster` (`routes/+layout.svelte`).
import { toast } from 'svelte-sonner';

export const toasts = {
	info(message: string): void {
		toast.info(message);
	},
	success(message: string): void {
		toast.success(message);
	},
	/** Errors stay longer than the default 4 s, so there is time to read them. */
	error(message: string): void {
		toast.error(message, { duration: 8000 });
	}
};
