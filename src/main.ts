import { createApp } from "vue";
import { createPinia } from "pinia";
import PrimeVue from "primevue/config";
import ToastService from "primevue/toastservice";
import Tooltip from "primevue/tooltip";

import App from "@/App.vue";
import { i18n } from "@/i18n";
import { WakenWaPreset } from "@/theme/primePreset";

import "@fontsource/noto-sans-sc/300.css";
import "@fontsource/noto-sans-sc/400.css";
import "@fontsource/noto-sans-sc/500.css";

import "@/styles.css";

const app = createApp(App);
const pinia = createPinia();

app.use(pinia);
app.use(i18n);
app.use(PrimeVue, {
  ripple: true,
  inputVariant: "filled",
  theme: {
    preset: WakenWaPreset,
    options: {
      darkModeSelector: false,
    },
  },
});
app.use(ToastService);
app.directive("tooltip", Tooltip);
app.mount("#app");
