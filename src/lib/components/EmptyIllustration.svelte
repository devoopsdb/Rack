<script lang="ts">
  interface Props {
    variant?: "empty" | "nomatch";
  }
  let { variant = "empty" }: Props = $props();
</script>

<svg
  class="empty-illustration"
  width="112"
  height="96"
  viewBox="0 0 112 96"
  fill="none"
  aria-hidden="true"
>
  {#if variant === "empty"}
    <ellipse cx="56" cy="82" rx="40" ry="8" fill="#E3E9FA" />
    <rect x="22" y="46" width="52" height="32" rx="8" fill="#8B5CF6" opacity="0.28" transform="rotate(-7 48 62)" />
    <rect x="32" y="38" width="52" height="34" rx="8" fill="#4F63E8" opacity="0.72" transform="rotate(4 58 55)" />
    <rect x="40" y="30" width="46" height="34" rx="8" fill="#FFFFFF" stroke="#CBD4E1" stroke-width="2" />
    <path d="M50 42h26M50 50h18" stroke="#4F63E8" stroke-width="3" stroke-linecap="round" />
    <circle cx="88" cy="22" r="7" fill="#E8A317" opacity="0.85" />
    <path d="M18 24l3 6 6 3-6 3-3 6-3-6-6-3 6-3 3-6Z" fill="#16A37B" opacity="0.8" />
  {:else}
    <ellipse cx="56" cy="82" rx="40" ry="8" fill="#E3E9FA" />
    <circle cx="52" cy="44" r="25" fill="#FFFFFF" stroke="#4F63E8" stroke-width="5" />
    <path d="m70 62 18 16" stroke="#4F63E8" stroke-width="6" stroke-linecap="round" />
    <path d="M41 44h22" stroke="#E85D75" stroke-width="4" stroke-linecap="round" />
    <circle cx="84" cy="24" r="6" fill="#E8A317" opacity="0.85" />
  {/if}
</svg>
