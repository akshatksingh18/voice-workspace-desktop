import { useEffect } from "react";

/** Asks again every two seconds while something outside this page can finish,
 *  such as a download that was started before the page was left and reopened. */
export const useRecheck = (waiting: boolean, refresh: () => unknown) => {
  useEffect(() => {
    if (!waiting) return;
    const timer = setInterval(refresh, 2000);
    return () => clearInterval(timer);
  }, [waiting, refresh]);
};
