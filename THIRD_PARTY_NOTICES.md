# Componentes de terceros

WinDrop integra `owly-awdl` y `owly-airdrop` 0.4.2 de
https://github.com/t4t5/owly, revisión fija
`6f2e8ea99aed0687558d78a1dd49154ab3a5fa76`.
Estos dos crates declaran licencia MIT; el backend Linux y sus componentes
heredados no se incluyen. El texto de licencia de Owly se reproduce abajo.
Las dependencias transitivas conservan sus propias licencias; `Cargo.lock` y
`package-lock.json` fijan las versiones utilizadas. Este aviso no constituye
un inventario completo de sus licencias.

## Owly — MIT License

Copyright (c) 2026 T4T5

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.

## @noble/hashes — MIT License

El cliente web incorpora SHA-256 incremental de `@noble/hashes` 2.x.

Copyright (c) 2022 Paul Miller (https://paulmillr.com)

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in
all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN
THE SOFTWARE.

## Referencias que no se incorporan

- `seemoo-lab/owl`: GPL-3.0-or-later según las cabeceras de sus fuentes; no
  se copia ni enlaza su código. Sus definiciones de protocolo sirven de referencia.
- `ZyphrZero/omdrop-windows`, actualmente Wayline: el repositorio anuncia GPLv3
  y usa un puente ESP32. No se copia ni enlaza su código.
- Npcap: dependencia opcional instalada por separado. No se redistribuye ni
  instala Npcap ni su SDK con WinDrop; no se presupone permiso de redistribución
  de sus binarios. Véase https://npcap.com/oem/.
