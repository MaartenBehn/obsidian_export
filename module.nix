{
  self,
}:
{
  config,
  lib,
  pkgs,
  ...
}:
let
  cfg = config.services.obsidian-export;

  contentDir = "${cfg.dataDir}/content";
  outputDir = "${cfg.dataDir}/public";
  workDir = "${cfg.dataDir}/quartz";

  quartzConfigFile = "${cfg.quartzConfig}";

  exporterEnv = {
    OBSIDIAN_EXPORT_NOTES = cfg.notesDir;
    OBSIDIAN_EXPORT_DESTINATION = contentDir;
    OBSIDIAN_EXPORT_DESTINATION_SOURCE = "${contentDir}/attachments";
    OBSIDIAN_EXPORT_TAGS = lib.concatStringsSep "," cfg.tags;
    OBSIDIAN_EXPORT_EXCLUDE = lib.concatStringsSep "," cfg.excludeFolders;
    OBSIDIAN_EXPORT_INDEX_FILE = cfg.indexFile;
  }
  // lib.optionalAttrs (cfg.source != null) {
    OBSIDIAN_EXPORT_SOURCE = cfg.source;
  };

  # A single proper derivation that produces the site. It uses the packaged
  # Quartz (source + node_modules) and never clones or installs at runtime.
  builder = pkgs.writeShellApplication {
    name = "obsidian-export-builder";
    runtimeInputs = [
      pkgs.coreutils
      pkgs.findutils
      pkgs.git
      pkgs.nodejs
    ];
    text = ''
      work=${lib.escapeShellArg workDir}
      quartz=${lib.escapeShellArg "${cfg.quartzPackage}"}
      stamp="$work/.quartz-source"

      if [ ! -f "$stamp" ] || [ "$(cat "$stamp")" != "$quartz" ]; then
        rm -rf "$work"
        mkdir -p "$work"
        shopt -s dotglob nullglob
        for item in "$quartz"/*; do
          if [ "$(basename "$item")" = node_modules ]; then
            continue
          fi
          cp -a "$item" "$work"/
        done
        chmod -R u+w "$work"
        ln -s "$quartz/node_modules" "$work/node_modules"
        printf '%s\n' "$quartz" > "$stamp"
      fi

      ${cfg.package}/bin/obsidian_export

      cp ${lib.escapeShellArg quartzConfigFile} "$work/quartz.config.yaml"
      cd "$work"
      node "$work/quartz/bootstrap-cli.mjs" build \
        -d ${lib.escapeShellArg contentDir} \
        -o ${lib.escapeShellArg outputDir} \
        -C "$work/quartz.config.yaml"

      chmod -R g+rX ${lib.escapeShellArg outputDir}
    '';
  };
in
{
  options.services.obsidian-export = {
    enable = lib.mkEnableOption "the obsidian_export note exporter and Quartz site builder";

    package = lib.mkOption {
      type = lib.types.package;
      default = self.packages.${pkgs.stdenv.hostPlatform.system}.obsidian_export;
      defaultText = lib.literalMD "the `obsidian_export` package from this flake";
      description = "The obsidian_export package that filters and copies the notes.";
    };

    quartzPackage = lib.mkOption {
      type = lib.types.package;
      default = self.packages.${pkgs.stdenv.hostPlatform.system}.quartz;
      defaultText = lib.literalMD "the `quartz` package from this flake";
      description = "The packaged Quartz site generator (source + node_modules).";
    };

    quartzConfig = lib.mkOption {
      type = lib.types.path;
      default = ./quartz.config.yaml;
      defaultText = lib.literalMD "the bundled `quartz.config.yaml`";
      description = "Quartz configuration file used to build the site.";
    };

    user = lib.mkOption {
      type = lib.types.str;
      default = "obsidian_export";
      description = "User that runs the exporter and owns the site data.";
    };

    group = lib.mkOption {
      type = lib.types.str;
      default = "nginx";
      description = "Group that owns the data directory and may read the built site.";
    };

    extraGroups = lib.mkOption {
      type = lib.types.listOf lib.types.str;
      default = [ ];
      description = "Extra groups the service user is added to (e.g. the notes group).";
    };

    dataDir = lib.mkOption {
      type = lib.types.str;
      default = "/var/lib/obsidian_export";
      description = "Writable working directory holding the Quartz tree, content and public site.";
    };

    notesDir = lib.mkOption {
      type = lib.types.str;
      default = "/notes";
      description = "Directory containing the Obsidian vault to export.";
    };

    source = lib.mkOption {
      type = lib.types.nullOr lib.types.str;
      default = null;
      description = "Fixed attachment source directory. Defaults to <notesDir>/Sources.";
    };

    tags = lib.mkOption {
      type = lib.types.listOf lib.types.str;
      default = [
        "uni"
        "shared"
      ];
      description = "Notes containing any of these tags are exported.";
    };

    excludeFolders = lib.mkOption {
      type = lib.types.listOf lib.types.str;
      default = [
        ".trash"
        ".obsidian"
        "Sources"
      ];
      description = "Folder names that are skipped while walking the vault.";
    };

    indexFile = lib.mkOption {
      type = lib.types.str;
      default = "uni Index.md";
      description = "File that is renamed to index.md in the output.";
    };

    startAt = lib.mkOption {
      type = lib.types.str;
      default = "Sat 03:45";
      description = "systemd calendar expression for the scheduled rebuild.";
    };
  };

  config = lib.mkIf cfg.enable {
    users.users.${cfg.user} = {
      isSystemUser = true;
      group = cfg.group;
      inherit (cfg) extraGroups;
      home = cfg.dataDir;
      homeMode = "0755";
    };

    systemd.tmpfiles.rules = [
      "d ${cfg.dataDir} 0755 ${cfg.user} ${cfg.group} -"
    ];

    systemd.services.obsidian-export = {
      description = "Export Obsidian notes and build the Quartz site";
      wantedBy = [ "multi-user.target" ];
      unitConfig.ConditionPathExists = "!${outputDir}/index.html";
      after = [ "network-online.target" ];
      wants = [ "network-online.target" ];
      environment = exporterEnv // {
        HOME = cfg.dataDir;
      };
      serviceConfig = {
        Type = "oneshot";
        User = cfg.user;
        Group = cfg.group;
        UMask = "0027";
        WorkingDirectory = cfg.dataDir;
        ExecStart = "${builder}/bin/obsidian-export-builder";
      };
    };

    systemd.timers.obsidian-export = {
      wantedBy = [ "timers.target" ];
      timerConfig = {
        OnCalendar = cfg.startAt;
        Persistent = true;
      };
    };
  };
}
