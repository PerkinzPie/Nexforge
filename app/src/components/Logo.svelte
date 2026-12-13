<script lang="ts">
  import mark from "../assets/brand/nexforge.svg";
</script>

<span class="brand">
  <img class="mark" src={mark} width="40" height="40" alt="" draggable="false" />
  <svg class="name" role="img" aria-label="Nexforge" viewBox="0 0 545 85" fill="currentColor" fill-rule="evenodd">
    <path transform="translate(0 0)" d="M0 84V0H17L49 52V9L58 0H67V84H50L18 32V75L9 84Z"/>
    <path transform="translate(79 0)" d="M0 14H55L44 29H17V41H46L36 55H17V69H46L55 84H0Z"/>
    <path transform="translate(143 0)" d="M0 14H20L33 35L46 14H66L43 48L67 84H46L32 61L18 84H-2L22 49Z"/>
    <path transform="translate(219 0)" d="M0 84V0H65L53 17H19V36H49L37 53H19V75L10 84Z"/>
    <path transform="translate(276 0)" d="M32 13Q65 13 65 45V53Q65 85 32 85Q0 85 0 53V45Q0 13 32 13ZM32 29Q18 29 18 45V53Q18 69 32 69Q47 69 47 53V45Q47 29 32 29Z"/>
    <path transform="translate(351 0)" d="M0 84V14H33Q59 14 59 37Q59 52 45 58L63 84H42L27 61H18V84ZM18 29V46H32Q41 46 41 37.5T32 29Z"/>
    <path transform="translate(418 0)" d="M61 19L54 33Q46 29 36 29Q18 29 18 47V52Q18 69 35 69Q41 69 45 67V56H31L37 42H62V78Q50 85 34 85Q0 85 0 53V46Q0 13 35 13Q50 13 61 19Z"/>
    <path transform="translate(490 0)" d="M0 14H55L44 29H17V41H46L36 55H17V69H46L55 84H0Z"/>
  </svg>
</span>

<style>
  .brand {
    display: inline-flex;
    align-items: center;
    gap: .35em;
    color: var(--nx-wordmark);
    font-size: var(--brand-size, 24px);
    height: 2em;
    flex: none;
    user-select: none;
  }
  .mark { width: 1.7em; height: auto; }
  .name { width: 5.1em; height: auto; }
</style>
