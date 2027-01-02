#!/usr/bin/env python3
"""Deterministic CycloneDX 1.5 SBOM + third-party notices for AutoAtlas.

The single source of truth is Cargo metadata:

    cargo metadata --format-version 1 --locked

From it this script renders (byte-for-byte reproducibly):

  * sbom/autoatlas.cdx.json     -- CycloneDX 1.5 JSON (application + libraries)
  * docs/THIRD_PARTY_NOTICES.md -- third-party license declarations table

No timestamps, serial numbers, UUIDs, random values or machine paths are
written.  Components are sorted by ``bom-ref``; dependency entries by ``ref``;
every ``dependsOn`` list by purl; notice rows by (name, version).  The script
uses only the Python 3
standard library and performs no network I/O itself: the only subprocess it
launches is ``cargo metadata`` (which may populate Cargo's own local crate
cache if it is cold, while ``--locked`` guarantees Cargo.lock is not changed).

Usage:
    python3 scripts/sbom.py --write [--root ROOT]
    python3 scripts/sbom.py --check [--root ROOT]

Exit codes:
    0  --write succeeded / --check matched the freshly generated outputs
    1  --check found a missing or stale output (run --write)
    2  operational error (missing cargo, cargo metadata failed, bad metadata)
"""

from __future__ import annotations

import argparse
import hashlib
import json
import re
import shutil
import subprocess
import sys
from pathlib import Path

TOOL_NAME = "autoatlas-sbom"
TOOL_VERSION = "1.0.0"

SBOM_REL = "sbom/autoatlas.cdx.json"
NOTICES_REL = "docs/THIRD_PARTY_NOTICES.md"

CYCLONEDX_SCHEMA = "http://cyclonedx.org/schema/bom-1.5.schema.json"

# ---------------------------------------------------------------------------
# SPDX identifier snapshot
# ---------------------------------------------------------------------------
# Used only to decide whether a Cargo `license` declaration is a complete,
# recognised SPDX expression that can be emitted as a CycloneDX `expression`
# without inventing meaning.  Sources: the SPDX license list as shipped in
# `spdx-license-ids` 3.0.21 (CC0-1.0) and `spdx-exceptions` 2.5.0
# (CC-BY-3.0).  Identifiers outside this snapshot, and legacy Cargo forms
# such as "MIT/Apache-2.0", are never guessed: they are kept verbatim as a
# named license instead.
# ---------------------------------------------------------------------------
SPDX_LICENSE_IDS = frozenset(
    """
0BSD 3D-Slicer-1.0 AAL ADSL AFL-1.1 AFL-1.2 AFL-2.0 AFL-2.1 AFL-3.0 AGPL-1.0-only
AGPL-1.0-or-later AGPL-3.0-only AGPL-3.0-or-later AMD-newlib AMDPLPA AML AML-glslang AMPAS
ANTLR-PD ANTLR-PD-fallback APAFML APL-1.0 APSL-1.0 APSL-1.1 APSL-1.2 APSL-2.0
ASWF-Digital-Assets-1.0 ASWF-Digital-Assets-1.1 Abstyles AdaCore-doc Adobe-2006
Adobe-Display-PostScript Adobe-Glyph Adobe-Utopia Afmparse Aladdin Apache-1.0 Apache-1.1
Apache-2.0 App-s2p Arphic-1999 Artistic-1.0 Artistic-1.0-Perl Artistic-1.0-cl8 Artistic-2.0
BSD-1-Clause BSD-2-Clause BSD-2-Clause-Darwin BSD-2-Clause-Patent BSD-2-Clause-Views
BSD-2-Clause-first-lines BSD-3-Clause BSD-3-Clause-Attribution BSD-3-Clause-Clear
BSD-3-Clause-HP BSD-3-Clause-LBNL BSD-3-Clause-Modification BSD-3-Clause-No-Military-License
BSD-3-Clause-No-Nuclear-License BSD-3-Clause-No-Nuclear-License-2014
BSD-3-Clause-No-Nuclear-Warranty BSD-3-Clause-Open-MPI BSD-3-Clause-Sun BSD-3-Clause-acpica
BSD-3-Clause-flex BSD-4-Clause BSD-4-Clause-Shortened BSD-4-Clause-UC BSD-4.3RENO
BSD-4.3TAHOE BSD-Advertising-Acknowledgement BSD-Attribution-HPND-disclaimer
BSD-Inferno-Nettverk BSD-Protection BSD-Source-Code BSD-Source-beginning-file BSD-Systemics
BSD-Systemics-W3Works BSL-1.0 BUSL-1.1 Baekmuk Bahyph Barr Beerware BitTorrent-1.0
BitTorrent-1.1 Bitstream-Charter Bitstream-Vera BlueOak-1.0.0 Boehm-GC Boehm-GC-without-fee
Borceux Brian-Gladman-2-Clause Brian-Gladman-3-Clause C-UDA-1.0 CAL-1.0
CAL-1.0-Combined-Work-Exception CATOSL-1.1 CC-BY-1.0 CC-BY-2.0 CC-BY-2.5 CC-BY-2.5-AU
CC-BY-3.0 CC-BY-3.0-AT CC-BY-3.0-AU CC-BY-3.0-DE CC-BY-3.0-IGO CC-BY-3.0-NL CC-BY-3.0-US
CC-BY-4.0 CC-BY-NC-1.0 CC-BY-NC-2.0 CC-BY-NC-2.5 CC-BY-NC-3.0 CC-BY-NC-3.0-DE CC-BY-NC-4.0
CC-BY-NC-ND-1.0 CC-BY-NC-ND-2.0 CC-BY-NC-ND-2.5 CC-BY-NC-ND-3.0 CC-BY-NC-ND-3.0-DE
CC-BY-NC-ND-3.0-IGO CC-BY-NC-ND-4.0 CC-BY-NC-SA-1.0 CC-BY-NC-SA-2.0 CC-BY-NC-SA-2.0-DE
CC-BY-NC-SA-2.0-FR CC-BY-NC-SA-2.0-UK CC-BY-NC-SA-2.5 CC-BY-NC-SA-3.0 CC-BY-NC-SA-3.0-DE
CC-BY-NC-SA-3.0-IGO CC-BY-NC-SA-4.0 CC-BY-ND-1.0 CC-BY-ND-2.0 CC-BY-ND-2.5 CC-BY-ND-3.0
CC-BY-ND-3.0-DE CC-BY-ND-4.0 CC-BY-SA-1.0 CC-BY-SA-2.0 CC-BY-SA-2.0-UK CC-BY-SA-2.1-JP
CC-BY-SA-2.5 CC-BY-SA-3.0 CC-BY-SA-3.0-AT CC-BY-SA-3.0-DE CC-BY-SA-3.0-IGO CC-BY-SA-4.0
CC-PDDC CC-PDM-1.0 CC-SA-1.0 CC0-1.0 CDDL-1.0 CDDL-1.1 CDL-1.0 CDLA-Permissive-1.0
CDLA-Permissive-2.0 CDLA-Sharing-1.0 CECILL-1.0 CECILL-1.1 CECILL-2.0 CECILL-2.1 CECILL-B
CECILL-C CERN-OHL-1.1 CERN-OHL-1.2 CERN-OHL-P-2.0 CERN-OHL-S-2.0 CERN-OHL-W-2.0 CFITSIO
CMU-Mach CMU-Mach-nodoc CNRI-Jython CNRI-Python CNRI-Python-GPL-Compatible COIL-1.0 CPAL-1.0
CPL-1.0 CPOL-1.02 CUA-OPL-1.0 Caldera Caldera-no-preamble Catharon ClArtistic Clips
Community-Spec-1.0 Condor-1.1 Cornell-Lossless-JPEG Cronyx Crossword CrystalStacker Cube
D-FSL-1.0 DEC-3-Clause DL-DE-BY-2.0 DL-DE-ZERO-2.0 DOC DRL-1.0 DRL-1.1 DSDP DocBook-Schema
DocBook-Stylesheet DocBook-XML Dotseqn ECL-1.0 ECL-2.0 EFL-1.0 EFL-2.0 EPICS EPL-1.0 EPL-2.0
EUDatagrid EUPL-1.0 EUPL-1.1 EUPL-1.2 Elastic-2.0 Entessa ErlPL-1.1 Eurosym FBM FDK-AAC
FSFAP FSFAP-no-warranty-disclaimer FSFUL FSFULLR FSFULLRWD FTL Fair Ferguson-Twofish
Frameworx-1.0 FreeBSD-DOC FreeImage Furuseth GCR-docs GD GFDL-1.1-invariants-only
GFDL-1.1-invariants-or-later GFDL-1.1-no-invariants-only GFDL-1.1-no-invariants-or-later
GFDL-1.1-only GFDL-1.1-or-later GFDL-1.2-invariants-only GFDL-1.2-invariants-or-later
GFDL-1.2-no-invariants-only GFDL-1.2-no-invariants-or-later GFDL-1.2-only GFDL-1.2-or-later
GFDL-1.3-invariants-only GFDL-1.3-invariants-or-later GFDL-1.3-no-invariants-only
GFDL-1.3-no-invariants-or-later GFDL-1.3-only GFDL-1.3-or-later GL2PS GLWTPL GPL-1.0-only
GPL-1.0-or-later GPL-2.0-only GPL-2.0-or-later GPL-3.0-only GPL-3.0-or-later Giftware Glide
Glulxe Graphics-Gems Gutmann HIDAPI HP-1986 HP-1989 HPND HPND-DEC HPND-Fenneberg-Livingston
HPND-INRIA-IMAG HPND-Intel HPND-Kevlin-Henney HPND-MIT-disclaimer HPND-Markus-Kuhn
HPND-Netrek HPND-Pbmplus HPND-UC HPND-UC-export-US HPND-doc HPND-doc-sell HPND-export-US
HPND-export-US-acknowledgement HPND-export-US-modify HPND-export2-US
HPND-merchantability-variant HPND-sell-MIT-disclaimer-xserver HPND-sell-regexpr
HPND-sell-variant HPND-sell-variant-MIT-disclaimer HPND-sell-variant-MIT-disclaimer-rev
HTMLTIDY HaskellReport Hippocratic-2.1 IBM-pibs ICU IEC-Code-Components-EULA IJG IJG-short
IPA IPL-1.0 ISC ISC-Veillard ImageMagick Imlib2 Info-ZIP Inner-Net-2.0 InnoSetup Intel
Intel-ACPI Interbase-1.0 JPL-image JPNIC JSON Jam JasPer-2.0 Kastrup Kazlib Knuth-CTAN
LAL-1.2 LAL-1.3 LGPL-2.0-only LGPL-2.0-or-later LGPL-2.1-only LGPL-2.1-or-later
LGPL-3.0-only LGPL-3.0-or-later LGPLLR LOOP LPD-document LPL-1.0 LPL-1.02 LPPL-1.0 LPPL-1.1
LPPL-1.2 LPPL-1.3a LPPL-1.3c LZMA-SDK-9.11-to-9.20 LZMA-SDK-9.22 Latex2e
Latex2e-translated-notice Leptonica LiLiQ-P-1.1 LiLiQ-R-1.1 LiLiQ-Rplus-1.1 Libpng
Linux-OpenIB Linux-man-pages-1-para Linux-man-pages-copyleft Linux-man-pages-copyleft-2-para
Linux-man-pages-copyleft-var Lucida-Bitmap-Fonts MIPS MIT MIT-0 MIT-CMU MIT-Click
MIT-Festival MIT-Khronos-old MIT-Modern-Variant MIT-Wu MIT-advertising MIT-enna MIT-feh
MIT-open-group MIT-testregex MITNFA MMIXware MPEG-SSG MPL-1.0 MPL-1.1 MPL-2.0
MPL-2.0-no-copyleft-exception MS-LPL MS-PL MS-RL MTLL Mackerras-3-Clause
Mackerras-3-Clause-acknowledgment MakeIndex Martin-Birgmeier McPhee-slideshow Minpack MirOS
Motosoto MulanPSL-1.0 MulanPSL-2.0 Multics Mup NAIST-2003 NASA-1.3 NBPL-1.0 NCBI-PD
NCGL-UK-2.0 NCL NCSA NGPL NICTA-1.0 NIST-PD NIST-PD-fallback NIST-Software NLOD-1.0 NLOD-2.0
NLPL NOSL NPL-1.0 NPL-1.1 NPOSL-3.0 NRL NTP NTP-0 Naumen NetCDF Newsletr Nokia Noweb
O-UDA-1.0 OAR OCCT-PL OCLC-2.0 ODC-By-1.0 ODbL-1.0 OFFIS OFL-1.0 OFL-1.0-RFN OFL-1.0-no-RFN
OFL-1.1 OFL-1.1-RFN OFL-1.1-no-RFN OGC-1.0 OGDL-Taiwan-1.0 OGL-Canada-2.0 OGL-UK-1.0
OGL-UK-2.0 OGL-UK-3.0 OGTSL OLDAP-1.1 OLDAP-1.2 OLDAP-1.3 OLDAP-1.4 OLDAP-2.0 OLDAP-2.0.1
OLDAP-2.1 OLDAP-2.2 OLDAP-2.2.1 OLDAP-2.2.2 OLDAP-2.3 OLDAP-2.4 OLDAP-2.5 OLDAP-2.6
OLDAP-2.7 OLDAP-2.8 OLFL-1.3 OML OPL-1.0 OPL-UK-3.0 OPUBL-1.0 OSET-PL-2.1 OSL-1.0 OSL-1.1
OSL-2.0 OSL-2.1 OSL-3.0 OpenPBS-2.3 OpenSSL OpenSSL-standalone OpenVision PADL PDDL-1.0
PHP-3.0 PHP-3.01 PPL PSF-2.0 Parity-6.0.0 Parity-7.0.0 Pixar Plexus
PolyForm-Noncommercial-1.0.0 PolyForm-Small-Business-1.0.0 PostgreSQL Python-2.0
Python-2.0.1 QPL-1.0 QPL-1.0-INRIA-2004 Qhull RHeCos-1.1 RPL-1.1 RPL-1.5 RPSL-1.0 RSA-MD
RSCPL Rdisc Ruby Ruby-pty SAX-PD SAX-PD-2.0 SCEA SGI-B-1.0 SGI-B-1.1 SGI-B-2.0 SGI-OpenGL
SGP4 SHL-0.5 SHL-0.51 SISSL SISSL-1.2 SL SMAIL-GPL SMLNJ SMPPL SNIA SPL-1.0 SSH-OpenSSH
SSH-short SSLeay-standalone SSPL-1.0 SWL Saxpath SchemeReport Sendmail Sendmail-8.23
Sendmail-Open-Source-1.1 SimPL-2.0 Sleepycat Soundex Spencer-86 Spencer-94 Spencer-99
SugarCRM-1.1.3 Sun-PPP Sun-PPP-2000 SunPro Symlinks TAPR-OHL-1.0 TCL TCP-wrappers TGPPL-1.0
TMate TORQUE-1.1 TOSL TPDL TPL-1.0 TTWL TTYP0 TU-Berlin-1.0 TU-Berlin-2.0 TermReadKey
ThirdEye TrustedQSL UCAR UCL-1.0 UMich-Merit UPL-1.0 URT-RLE Ubuntu-font-1.0 Unicode-3.0
Unicode-DFS-2015 Unicode-DFS-2016 Unicode-TOU UnixCrypt Unlicense VOSTROM VSL-1.0 Vim W3C
W3C-19980720 W3C-20150513 WTFPL Watcom-1.0 Widget-Workshop Wsuipa X11
X11-distribute-modifications-variant X11-swapped XFree86-1.1 XSkat Xdebug-1.03 Xerox Xfig
Xnet YPL-1.0 YPL-1.1 ZPL-1.1 ZPL-2.0 ZPL-2.1 Zed Zeeff Zend-2.0 Zimbra-1.3 Zimbra-1.4 Zlib
any-OSI any-OSI-perl-modules bcrypt-Solar-Designer blessing bzip2-1.0.6 check-cvs checkmk
copyleft-next-0.3.0 copyleft-next-0.3.1 curl cve-tou diffmark dtoa dvipdfm eGenix etalab-2.0
fwlw gSOAP-1.3b generic-xts gnuplot gtkbook hdparm iMatix libpng-2.0 libselinux-1.0 libtiff
libutil-David-Nugent lsof magaz mailprio metamail mpi-permissive mpich2 mplus pkgconf
pnmstitch psfrag psutils python-ldap radvd snprintf softSurfer ssh-keyscan swrule
threeparttable ulem w3m wwl xinetd xkeyboard-config-Zinoviev xlock xpp xzoom
zlib-acknowledgement
""".split()
)

SPDX_EXCEPTION_IDS = frozenset(
    """
389-exception Asterisk-exception Autoconf-exception-2.0 Autoconf-exception-3.0
Autoconf-exception-generic Autoconf-exception-generic-3.0 Autoconf-exception-macro
Bison-exception-1.24 Bison-exception-2.2 Bootloader-exception CLISP-exception-2.0
Classpath-exception-2.0 DigiRule-FOSS-exception FLTK-exception Fawkes-Runtime-exception
Font-exception-2.0 GCC-exception-2.0 GCC-exception-2.0-note GCC-exception-3.1 GNAT-exception
GNOME-examples-exception GNU-compiler-exception GPL-3.0-interface-exception
GPL-3.0-linking-exception GPL-3.0-linking-source-exception GPL-CC-1.0
GStreamer-exception-2005 GStreamer-exception-2008 Gmsh-exception KiCad-libraries-exception
LGPL-3.0-linking-exception LLGPL LLVM-exception LZMA-exception Libtool-exception
Linux-syscall-note OCCT-exception-1.0 OCaml-LGPL-linking-exception
OpenJDK-assembly-exception-1.0 PS-or-PDF-font-exception-20170817
QPL-1.0-INRIA-2004-exception Qt-GPL-exception-1.0 Qt-LGPL-exception-1.1 Qwt-exception-1.0
SANE-exception SHL-2.0 SHL-2.1 SWI-exception Swift-exception Texinfo-exception
UBDL-exception Universal-FOSS-exception-1.0 WxWindows-exception-3.1
cryptsetup-OpenSSL-exception eCos-exception-2.0 fmt-exception freertos-exception-2.0
gnu-javamail-exception i2p-gpl-java-exception libpri-OpenH323-exception mif-exception
openvpn-openssl-exception stunnel-exception u-boot-exception-2.0 vsftpd-openssl-exception
x11vnc-openssl-exception
""".split()
)


class SbomError(Exception):
    """Operational error: reported on stderr with exit code 2."""


# ---------------------------------------------------------------------------
# SPDX expression recognition (syntax + identifier snapshot, no guessing)
# ---------------------------------------------------------------------------

_TOKEN_RE = re.compile(r"\s*(\(|\)|[A-Za-z0-9][A-Za-z0-9.+\-]*)")
_NAME_RE = re.compile(r"^[A-Za-z0-9_.-]+$")
_VERSION_RE = re.compile(r"^[A-Za-z0-9_.+-]+$")

_AND = "AND"
_OR = "OR"
_WITH = "WITH"


def _tokenize_spdx(expression):
    """Split an SPDX expression into tokens, or return None if malformed."""
    tokens = []
    pos = 0
    length = len(expression)
    while pos < length:
        match = _TOKEN_RE.match(expression, pos)
        if match is None:
            return None
        tokens.append(match.group(1))
        pos = match.end()
    return tokens


def _parse_spdx_simple(tokens, index):
    if index >= len(tokens):
        return None
    token = tokens[index]
    if token == "(":
        index = _parse_spdx_or(tokens, index + 1)
        if index is None or index >= len(tokens) or tokens[index] != ")":
            return None
        return index + 1
    if token in (_AND, _OR, _WITH, ")"):
        return None
    if token not in SPDX_LICENSE_IDS:
        return None
    return index + 1


def _parse_spdx_with(tokens, index):
    index = _parse_spdx_simple(tokens, index)
    if index is None:
        return None
    if index < len(tokens) and tokens[index] == _WITH:
        index += 1
        if index >= len(tokens) or tokens[index] not in SPDX_EXCEPTION_IDS:
            return None
        index += 1
    return index


def _parse_spdx_and(tokens, index):
    index = _parse_spdx_with(tokens, index)
    if index is None:
        return None
    while index < len(tokens) and tokens[index] == _AND:
        index = _parse_spdx_with(tokens, index + 1)
        if index is None:
            return None
    return index


def _parse_spdx_or(tokens, index):
    index = _parse_spdx_and(tokens, index)
    if index is None:
        return None
    while index < len(tokens) and tokens[index] == _OR:
        index = _parse_spdx_and(tokens, index + 1)
        if index is None:
            return None
    return index


def is_spdx_expression(expression):
    """True only when *expression* parses as SPDX using known identifiers.

    Parentheses, AND / OR / WITH and the embedded license/exception ID
    snapshot are supported.  Anything else (legacy Cargo 'MIT/Apache-2.0',
    unknown identifiers, free text) returns False so it can be preserved as
    a named license instead of being rewritten or guessed.
    """
    tokens = _tokenize_spdx(expression)
    if not tokens:
        return False
    end = _parse_spdx_or(tokens, 0)
    return end == len(tokens)


def classify_license(raw):
    """Return ``(licenses, status, raw_value)`` for one Cargo ``license`` field.

    status is one of:
      * ``spdx-expression``      -> licenses = [{"expression": raw}]
      * ``non-spdx-declaration`` -> licenses = [{"license": {"name": raw}}]
      * ``unknown``              -> licenses = []  (metadata had no license)
    """
    value = (raw or "").strip()
    if not value:
        return [], "unknown", ""
    if is_spdx_expression(value):
        return [{"expression": value}], "spdx-expression", value
    return [{"license": {"name": value}}], "non-spdx-declaration", value


def _purl(name, version):
    return "pkg:cargo/%s@%s" % (name, version)


# ---------------------------------------------------------------------------
# Cargo metadata
# ---------------------------------------------------------------------------


def load_cargo_metadata(root):
    """Run ``cargo metadata --format-version 1 --locked`` in *root*."""
    if not root.is_dir():
        raise SbomError("root directory does not exist: %s" % root)
    if not (root / "Cargo.toml").is_file():
        raise SbomError("no Cargo.toml under root: %s" % root)
    cargo = shutil.which("cargo")
    if cargo is None:
        raise SbomError(
            "`cargo` was not found on PATH; install a Rust toolchain or add "
            "Cargo's bin directory (for example ~/.cargo/bin) to PATH"
        )
    command = [cargo, "metadata", "--format-version", "1", "--locked"]
    try:
        proc = subprocess.run(
            command,
            cwd=str(root),
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            check=False,
        )
    except OSError as exc:
        raise SbomError("could not run `cargo metadata`: %s" % exc) from exc
    if proc.returncode != 0:
        stderr_text = proc.stderr.decode("utf-8", "replace").strip()
        tail = "\n".join(stderr_text.splitlines()[-25:]) or "(no stderr)"
        raise SbomError(
            "`cargo metadata --format-version 1 --locked` failed with exit code "
            "%d. Cargo.lock must be present and in sync with Cargo.toml.\n%s"
            % (proc.returncode, tail)
        )
    try:
        metadata = json.loads(proc.stdout.decode("utf-8"))
    except (UnicodeDecodeError, ValueError) as exc:
        raise SbomError("could not parse `cargo metadata` JSON output: %s" % exc) from exc
    if not isinstance(metadata, dict):
        raise SbomError("unexpected `cargo metadata` output: top level is not an object")
    return metadata


# ---------------------------------------------------------------------------
# Model -> CycloneDX 1.5
# ---------------------------------------------------------------------------


def _as_text(value, label):
    if not isinstance(value, str) or not value.strip():
        raise SbomError("cargo metadata package is missing %s" % label)
    return value.strip()


def build_bom(metadata):
    """Return ``(bom, rows, stats)`` derived only from *metadata*."""
    packages = metadata.get("packages")
    resolve = metadata.get("resolve")
    if not isinstance(packages, list) or not isinstance(resolve, dict):
        raise SbomError("unexpected `cargo metadata` output: missing packages/resolve")
    root_id = resolve.get("root")
    if not isinstance(root_id, str) or not root_id:
        raise SbomError(
            "cargo metadata reported no `resolve.root`; scripts/sbom.py supports "
            "a single root package workspace only"
        )
    nodes = resolve.get("nodes")
    if not isinstance(nodes, list):
        raise SbomError("unexpected `cargo metadata` output: missing resolve.nodes")

    pkg_by_id = {}
    for pkg in packages:
        if not isinstance(pkg, dict):
            raise SbomError("unexpected `cargo metadata` package entry")
        pid = pkg.get("id")
        if not isinstance(pid, str) or not pid:
            raise SbomError("cargo metadata package without an id")
        if pid in pkg_by_id:
            raise SbomError("duplicate package id in cargo metadata: %s" % pid)
        pkg_by_id[pid] = pkg
    if root_id not in pkg_by_id:
        raise SbomError("`resolve.root` is not present in cargo metadata packages")

    node_by_id = {}
    for node in nodes:
        if not isinstance(node, dict) or not isinstance(node.get("id"), str):
            raise SbomError("unexpected `cargo metadata` resolve node")
        nid = node["id"]
        if nid in node_by_id:
            raise SbomError("duplicate resolve node id in cargo metadata: %s" % nid)
        if nid not in pkg_by_id:
            raise SbomError("resolve node %s has no matching package" % nid)
        node_by_id[nid] = node
    if root_id not in node_by_id:
        raise SbomError("`resolve.root` has no resolve node in cargo metadata")

    purl_by_id = {}
    purl_owner = {}
    for pid, pkg in pkg_by_id.items():
        name = _as_text(pkg.get("name"), "name")
        version = _as_text(pkg.get("version"), "version")
        if not _NAME_RE.match(name):
            raise SbomError("crate name cannot be represented in a purl: %r" % name)
        if not _VERSION_RE.match(version):
            raise SbomError("crate version cannot be represented in a purl: %r" % version)
        purl = _purl(name, version)
        if purl in purl_owner:
            raise SbomError(
                "two cargo metadata packages map to the same purl %s; refusing "
                "to emit ambiguous bom-refs" % purl
            )
        purl_owner[purl] = pid
        purl_by_id[pid] = purl

    # Root package -> metadata.component (type application).
    root_pkg = pkg_by_id[root_id]
    root_name = _as_text(root_pkg.get("name"), "name")
    root_version = _as_text(root_pkg.get("version"), "version")
    root_purl = purl_by_id[root_id]
    root_licenses, root_status, root_license_raw = classify_license(root_pkg.get("license"))
    root_component = {
        "type": "application",
        "bom-ref": root_purl,
        "name": root_name,
        "version": root_version,
        "purl": root_purl,
        "licenses": root_licenses,
    }
    if root_status != "spdx-expression":
        root_component["properties"] = [
            {"name": "autoatlas:license-status", "value": root_status}
        ]

    components = []
    rows = []
    unknown = []
    non_spdx = []
    spdx_count = 0
    for pid, pkg in pkg_by_id.items():
        if pid == root_id:
            continue
        name = pkg["name"].strip()
        version = pkg["version"].strip()
        purl = purl_by_id[pid]
        licenses, status, raw_license = classify_license(pkg.get("license"))
        if status == "spdx-expression":
            spdx_count += 1
        elif status == "non-spdx-declaration":
            non_spdx.append((name, version, raw_license))
        else:
            unknown.append((name, version))
        component = {
            "type": "library",
            "bom-ref": purl,
            "name": name,
            "version": version,
            "purl": purl,
            "licenses": licenses,
        }
        if status != "spdx-expression":
            # CycloneDX 1.5 has no free-form "x-..." field; `properties` is the
            # schema-defined extension point.  Missing licenses stay empty
            # (`licenses: []`) and are marked unknown here, never filled in.
            component["properties"] = [
                {"name": "autoatlas:license-status", "value": status}
            ]
        components.append(component)
        rows.append(
            {
                "name": name,
                "version": version,
                "purl": purl,
                "license": raw_license,
                "status": status,
                "repository": (pkg.get("repository") or "").strip(),
            }
        )
    components.sort(key=lambda item: item["bom-ref"])
    # Notices are ordered by crate name then version (not by purl: '@' sorts
    # after '-', which would place "anstyle-parse" before "anstyle").
    rows.sort(key=lambda item: (item["name"], item["version"], item["purl"]))

    # Dependencies: every package gets an entry; direct edges come from
    # resolve.nodes[].deps[].pkg (duplicates collapsed, sorted by purl).
    dep_entries = []
    edge_count = 0
    for pid in sorted(pkg_by_id, key=lambda p: purl_by_id[p]):
        node = node_by_id.get(pid)
        deps = node.get("deps", []) if node is not None else []
        if not isinstance(deps, list):
            raise SbomError("unexpected resolve node deps for %s" % purl_by_id[pid])
        targets = set()
        for dep in deps:
            target = dep.get("pkg") if isinstance(dep, dict) else None
            if not isinstance(target, str) or target not in purl_by_id:
                raise SbomError(
                    "resolve node %s references a package missing from metadata: %r"
                    % (purl_by_id[pid], target)
                )
            targets.add(purl_by_id[target])
        depends_on = sorted(targets)
        edge_count += len(depends_on)
        dep_entries.append({"ref": purl_by_id[pid], "dependsOn": depends_on})
    dep_entries.sort(key=lambda item: item["ref"])

    bom = {
        "$schema": CYCLONEDX_SCHEMA,
        "bomFormat": "CycloneDX",
        "specVersion": "1.5",
        "version": 1,
        "metadata": {
            "tools": [{"name": TOOL_NAME, "version": TOOL_VERSION}],
            "component": root_component,
        },
        "components": components,
        "dependencies": dep_entries,
    }
    _self_check(bom)

    stats = {
        "root_name": root_name,
        "root_version": root_version,
        "root_license": root_license_raw,
        "root_status": root_status,
        "package_count": len(pkg_by_id),
        "component_count": len(components),
        "spdx_count": spdx_count,
        "non_spdx_count": len(non_spdx),
        "unknown_count": len(unknown),
        "unknown": unknown,
        "non_spdx": non_spdx,
        "dependency_count": len(dep_entries),
        "edge_count": edge_count,
    }
    return bom, rows, stats


def _self_check(bom):
    """Small structural self-check (not a CycloneDX schema validator)."""
    try:
        if bom["bomFormat"] != "CycloneDX" or bom["specVersion"] != "1.5":
            raise SbomError("self-check failed: bomFormat/specVersion")
        root_ref = bom["metadata"]["component"]["bom-ref"]
        refs = [root_ref] + [c["bom-ref"] for c in bom["components"]]
        if len(set(refs)) != len(refs):
            raise SbomError("self-check failed: duplicate bom-ref")
        for comp in bom["components"]:
            for key in ("type", "bom-ref", "name", "version", "purl", "licenses"):
                if key not in comp:
                    raise SbomError("self-check failed: component missing %s" % key)
            if comp["type"] != "library" or comp["purl"] != comp["bom-ref"]:
                raise SbomError("self-check failed: component type/purl mismatch")
            if not isinstance(comp["licenses"], list):
                raise SbomError("self-check failed: licenses must be a list")
        dep_refs = [entry["ref"] for entry in bom["dependencies"]]
        if sorted(dep_refs) != sorted(refs):
            raise SbomError("self-check failed: dependencies do not cover every bom-ref")
        known = set(refs)
        for entry in bom["dependencies"]:
            for target in entry["dependsOn"]:
                if target not in known:
                    raise SbomError(
                        "self-check failed: dangling dependency %s -> %s"
                        % (entry["ref"], target)
                    )
    except (KeyError, TypeError) as exc:
        raise SbomError("self-check failed: malformed model (%s)" % exc) from exc


# ---------------------------------------------------------------------------
# Rendering
# ---------------------------------------------------------------------------


def render_sbom(bom):
    text = json.dumps(bom, ensure_ascii=False, indent=2, sort_keys=True) + "\n"
    return text.encode("utf-8")


def _md_cell(text):
    return " ".join(text.split()).replace("|", "\\|")


def _license_cell(row):
    if row["status"] == "unknown":
        return "**UNKNOWN**（metadata 未声明 `license`）"
    raw = _md_cell(row["license"])
    if "`" in raw:
        return raw
    return "`" + raw + "`"


def render_notices(stats, rows):
    """Deterministic Markdown, rendered from the same metadata as the SBOM."""
    lines = []
    add = lines.append

    add("# AutoAtlas 第三方依赖许可声明（Third-Party Notices）")
    add("")
    add("> 本文件由 [`scripts/sbom.py`](../scripts/sbom.py) 根据 `cargo metadata --format-version 1 --locked` 自动生成，请勿手工编辑。")
    add("> 重新生成：`python3 scripts/sbom.py --write`；一致性校验：`python3 scripts/sbom.py --check`。")
    add("")
    if stats["root_status"] == "unknown":
        root_lic = "UNKNOWN（metadata 未声明）"
    else:
        root_lic = "`%s`" % _md_cell(stats["root_license"])
    add(
        "根项目 **AutoAtlas**（`%s` %s）的许可证为 **%s**（来自 `Cargo.toml`；许可证全文见仓库根目录 [`LICENSE`](../LICENSE)）。下文只列第三方 crate；根项目在 SBOM 中作为 `metadata.component`（`type: application`，`bom-ref: %s`）出现，不重复列入 `components`。"
        % (stats["root_name"], stats["root_version"], root_lic, _purl(stats["root_name"], stats["root_version"]))
    )
    add("")
    add("## 摘要")
    add("")
    add("- 第三方 crate：**%d** 个（不含根项目）；`cargo metadata` 包总数（含根项目）：%d 个。" % (stats["component_count"], stats["package_count"]))
    add("- 许可证来源：各 crate 的 `Cargo.toml` `license` 字段（`cargo metadata` 的 `license`）。未联网下载各 crate 的 LICENSE 文本，未逐文件审计；本表**不构成法律意见**。")
    add("- 有效 SPDX 表达式（SBOM 写入 `licenses[].expression`）：%d 个。" % stats["spdx_count"])
    add("- 非 SPDX 表达式（原样保留为 SBOM `licenses[].license.name`，不改写、不猜测）：%d 个。" % stats["non_spdx_count"])
    add("- 未知许可证（metadata `license` 为空/缺失；SBOM `licenses: []` 且组件 `properties` 标 `autoatlas:license-status=unknown`）：**%d** 个。" % stats["unknown_count"])
    add("- SBOM 依赖图：%d 个 `bom-ref` 条目（根项目 + 全部第三方组件），%d 条直接依赖边；取自 `cargo metadata` 的 `resolve.nodes[].deps[].pkg`（去重；含 dev/build 与其它 target 条件边）。" % (stats["dependency_count"], stats["edge_count"]))
    add("")

    if stats["unknown"]:
        add("### 未知许可证的 crate（metadata 未声明）")
        add("")
        for name, version in stats["unknown"]:
            add("- `%s` %s" % (name, version))
        add("")
    if stats["non_spdx"]:
        add("### 非 SPDX 表达式（Cargo 旧式声明等，原样保留）")
        add("")
        for name, version, raw in stats["non_spdx"]:
            add("- `%s` %s — `%s`" % (name, version, _md_cell(raw)))
        add("")

    add("## 第三方 crate 清单")
    add("")
    add("按 crate 名称、版本排序；许可证列为 `Cargo.toml` 声明的原值，`Repository` 取自 metadata 的 `repository` 字段（缺失显示 `—`）。")
    add("")
    add("| Crate | Version | License（metadata 原值） | Repository |")
    add("|---|---|---|---|")
    for row in rows:
        repo = _md_cell(row["repository"]) if row["repository"] else "—"
        add("| %s | %s | %s | %s |" % (row["name"], row["version"], _license_cell(row), repo))
    add("")
    add("## 说明")
    add("")
    add("- SBOM 中第三方组件的 `bom-ref` 与 `purl` 均为 `pkg:cargo/<name>@<version>`；根项目的 `bom-ref` 为 `%s`。" % _purl(stats["root_name"], stats["root_version"]))
    add("- SPDX 判定基于脚本内置的 license ID / exception 快照（`spdx-license-ids` 3.0.21、`spdx-exceptions` 2.5.0）。不在快照内的标识符不会被改写成 `expression`，而是以原始声明作为 `license.name` 保留。")
    add("- 未被识别为 SPDX 表达式的声明（如 `MIT/Apache-2.0`、`Unlicense/MIT` 这类 Cargo 旧式斜杠写法）不是合法 SPDX 表达式，因此不擅自转换为 `OR`，只按 `license.name` 原样呈现。")
    add("- 许可证文本与版权声明以各 crate 发布包内的文件为准；本清单只记录 metadata 声明，不是法律意见，也不代表已审计源代码。")
    add("- 覆盖范围是 `cargo metadata` 按 `Cargo.lock` 解析到的全部包（含 dev、build 及其它 target 条件依赖），不等同于发布二进制的实际运行时成分，也不涵盖 Rust 工具链、系统库或 CI 依赖。")
    add("- 本文件不含时间戳；相同的 `Cargo.lock`/metadata 输入重复生成时字节一致。")
    add("")
    return "\n".join(lines).encode("utf-8")


# ---------------------------------------------------------------------------
# Entry point
# ---------------------------------------------------------------------------


def render_for_root(root):
    metadata = load_cargo_metadata(root)
    bom, rows, stats = build_bom(metadata)
    outputs = {
        SBOM_REL: render_sbom(bom),
        NOTICES_REL: render_notices(stats, rows),
    }
    return outputs, stats


def _summary(stats):
    return (
        "packages: %d (%d third-party components + root %s %s); "
        "dependencies: %d entries / %d direct edges; "
        "licenses: %d spdx-expression, %d non-spdx-declaration, %d unknown"
        % (
            stats["package_count"],
            stats["component_count"],
            stats["root_name"],
            stats["root_version"],
            stats["dependency_count"],
            stats["edge_count"],
            stats["spdx_count"],
            stats["non_spdx_count"],
            stats["unknown_count"],
        )
    )


def main(argv=None):
    parser = argparse.ArgumentParser(
        prog="sbom.py",
        description=(
            "Generate or verify AutoAtlas' deterministic CycloneDX 1.5 SBOM and "
            "third-party notices from `cargo metadata --format-version 1 --locked`."
        ),
    )
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument(
        "--write",
        action="store_true",
        help="(re)generate sbom/autoatlas.cdx.json and docs/THIRD_PARTY_NOTICES.md",
    )
    mode.add_argument(
        "--check",
        action="store_true",
        help="recompute and compare both generated files byte-for-byte (no writes); exit 1 on drift",
    )
    parser.add_argument(
        "--root",
        metavar="DIR",
        default=None,
        help="repository root (default: the directory that contains scripts/sbom.py)",
    )
    args = parser.parse_args(argv)

    if args.root is None:
        root = Path(__file__).resolve().parent.parent
    else:
        root = Path(args.root).expanduser().resolve()

    try:
        outputs, stats = render_for_root(root)
    except SbomError as exc:
        print("sbom: error: %s" % exc, file=sys.stderr)
        return 2

    if args.write:
        for rel in (SBOM_REL, NOTICES_REL):
            data = outputs[rel]
            target = root / rel
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes(data)
            print("wrote %s (%d bytes, sha256 %s)" % (rel, len(data), hashlib.sha256(data).hexdigest()))
        print("sbom: " + _summary(stats))
        return 0

    # --check: read-only byte comparison against freshly computed outputs.
    problems = []
    for rel in (SBOM_REL, NOTICES_REL):
        expected = outputs[rel]
        target = root / rel
        if not target.is_file():
            problems.append("%s: missing (run `python3 scripts/sbom.py --write`)" % rel)
            continue
        actual = target.read_bytes()
        if actual != expected:
            problems.append(
                "%s: differs from the freshly generated output (run `python3 scripts/sbom.py --write`)" % rel
            )
            continue
        print("OK %s (%d bytes, sha256 %s)" % (rel, len(actual), hashlib.sha256(actual).hexdigest()))
    if problems:
        for problem in problems:
            print("sbom: check failed: %s" % problem, file=sys.stderr)
        print("sbom: check FAILED; generated files are missing or stale", file=sys.stderr)
        return 1
    print("sbom: check passed: both outputs match cargo metadata")
    print("sbom: " + _summary(stats))
    return 0


if __name__ == "__main__":
    sys.exit(main())
