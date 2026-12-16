<script lang="ts">
  import { t } from "../i18n/index.svelte";
  import {
    combineDateTime,
    isPastLocalIso,
    isValidLocalIso,
    nowTimeHm,
    todayIso,
    toLocalIso,
  } from "../dates";
  import DatePicker from "./DatePicker.svelte";
  import TimeField from "./TimeField.svelte";

  interface Props {
    value?: string;
    error?: string;
  }

  let { value = $bindable(""), error = $bindable("") }: Props = $props();

  const initial = isValidLocalIso(value) ? value : toLocalIso(new Date());
  let datePart = $state(initial.slice(0, 10));
  let timePart = $state(initial.slice(11, 16));
  let dateError = $state("");
  let timeError = $state("");

  $effect(() => {
    if (dateError) {
      error = dateError;
      return;
    }
    if (timeError) {
      error = timeError;
      return;
    }
    const combined = combineDateTime(datePart, timePart);
    if (!combined) {
      error = t("dateInvalid");
      return;
    }
    if (!isPastLocalIso(combined)) {
      error = t("dateTimeFuture");
      return;
    }
    error = "";
    value = combined;
  });

  function setNow() {
    datePart = todayIso();
    timePart = nowTimeHm();
    dateError = "";
    timeError = "";
  }
</script>

<fieldset class="date-time-field">
  <legend>{t("fieldDateTime")}</legend>
  <div class="date-time-row">
    <div class="field">
      <label for="rack-datetime-date">{t("fieldDate")}</label>
      <DatePicker
        id="rack-datetime-date"
        bind:value={datePart}
        bind:error={dateError}
        required={true}
        allowFuture={false}
        allowClear={false}
      />
    </div>
    <div class="field">
      <label for="rack-datetime-time">{t("fieldTime")}</label>
      <TimeField
        id="rack-datetime-time"
        bind:value={timePart}
        bind:error={timeError}
        required={true}
      />
    </div>
    <button type="button" class="btn btn-secondary now-btn" onclick={setNow}>
      {t("commonNow")}
    </button>
  </div>
  {#if error && !dateError && !timeError}
    <p class="field-error" role="alert">{error}</p>
  {/if}
</fieldset>
