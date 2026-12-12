use std::process::ExitCode;

mod calib;
mod crc;
mod env;
mod layout;
mod mac;
mod profile;
mod source;
mod ubi;
mod ubifs;
mod xml;

use env::EnvSet;

fn read_file(path: &str) -> Result<Vec<u8>, String> {
    std::fs::read(path).map_err(|e| format!("cannot read {path}: {e}"))
}

fn arg_value(args: &[String], key: &str) -> Result<String, String> {
    args.iter()
        .position(|a| a == key)
        .and_then(|i| args.get(i + 1))
        .cloned()
        .ok_or_else(|| format!("missing required argument {key} <file>"))
}

fn load_env(args: &[String]) -> Result<EnvSet, String> {
    let primary = read_file(&arg_value(args, "--env")?)?;
    let secondary = match args.iter().position(|a| a == "--env2") {
        Some(i) => Some(read_file(args.get(i + 1).ok_or("--env2 requires a file")?)?),
        None => None,
    };
    let mut parts = vec![primary];
    if let Some(extra) = secondary {
        parts.push(extra);
    }
    let refs: Vec<&[u8]> = parts.iter().map(|p| p.as_slice()).collect();
    env::load(&refs)
}

fn extract(
    args: &[String],
    model: &profile::Model,
) -> Result<(Option<ubi::Image>, Vec<layout::Section>), String> {
    let env = if model.requires_env {
        Some(load_env(args)?)
    } else {
        None
    };
    let static_conf = if model.requires_static_conf {
        let raw = read_file(&arg_value(args, "--static-conf")?)?;
        Some(env::load_static_conf(&raw)?)
    } else {
        None
    };
    let device = if model.requires_device {
        let raw = read_file(&arg_value(args, "--device")?)?;
        Some(ubi::parse(&raw)?)
    } else {
        None
    };
    let input = profile::Input {
        env: env.as_ref(),
        static_conf: static_conf.as_ref(),
        device: device.as_ref(),
    };
    let sections = (model.extract)(&input)?;
    Ok((device, sections))
}

fn run(args: &[String]) -> Result<String, String> {
    match args.first().map(|s| s.as_str()) {
        Some("build") => {
            let model = profile::model(&arg_value(args, "--model")?)?;
            let output = arg_value(args, "-o")?;
            let (_, sections) = extract(args, model)?;
            let bin = layout::build(model.image_size, &sections)?;
            std::fs::write(&output, &bin)
                .map_err(|e| format!("cannot write {output}: {e}"))?;
            let mut report = format!(
                "factory image: {} ({} bytes) -> {}\n",
                model.name,
                bin.len(),
                output
            );
            for section in &sections {
                let spec = layout::field(section.name)?;
                report.push_str(&format!(
                    "  0x{:06x}  {:<22} size={:<8} crc=0x{:08x}\n",
                    spec.offset,
                    spec.name,
                    section.data.len(),
                    crc::zlib(&section.data)
                ));
            }
            Ok(report)
        }
        Some("dump") => {
            let model = profile::model(&arg_value(args, "--model")?)?;
            let (image, sections) = extract(args, model)?;
            let mut report = format!("model: {} ({} bytes)\n", model.name, model.image_size);
            if let Some(image) = &image {
                report.push_str(&format!(
                    "ubi: peb={} leb={} volumes={:?}\n",
                    image.peb_size,
                    image.leb_size,
                    image.volumes.keys().collect::<Vec<_>>()
                ));
            }
            for section in &sections {
                let spec = layout::field(section.name)?;
                let value = layout::format_section(section)?;
                report.push_str(&format!(
                    "  0x{:06x}  {:<22} {}\n",
                    spec.offset, spec.name, value
                ));
            }
            Ok(report)
        }
        _ => {
            let models: Vec<_> = profile::MODELS.iter().map(|model| model.name).collect();
            let env_models: Vec<_> = profile::MODELS
                .iter()
                .filter(|model| model.requires_env)
                .map(|model| model.name)
                .collect();
            let static_conf_models: Vec<_> = profile::MODELS
                .iter()
                .filter(|model| model.requires_static_conf)
                .map(|model| model.name)
                .collect();
            let device_models: Vec<_> = profile::MODELS
                .iter()
                .filter(|model| model.requires_device)
                .map(|model| model.name)
                .collect();
            Err(format!(
                "usage: rtl9617c-factory <build|dump> --model <{}> [--env <file> [--env2 <file>]] [--static-conf <file>] [--device <file>] [-o <out.bin>]\n--env required: {}\n--static-conf required: {}\n--device required: {}",
                models.join("|"),
                env_models.join(", "),
                static_conf_models.join(", "),
                device_models.join(", ")
            ))
        }
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(report) => {
            print!("{report}");
            ExitCode::SUCCESS
        }
        Err(message) => {
            eprintln!("error: {message}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn usage_error() {
        assert!(run(&[]).is_err());
    }

    #[test]
    fn input_requirements_are_model_specific() {
        for command in ["build", "dump"] {
            let mut args: Vec<_> = [command, "--model", "", "-o", "unused.bin"]
                .into_iter()
                .map(str::to_string)
                .collect();
            for (model, required) in [
                ("tianyi-tyfza1-2p5g", "--device"),
                ("tianyi-tyfza1-4ge", "--device"),
                ("tianyi-tyfza1-2p5g-asic", "--device"),
                ("tianyi-tyfza1-4ge-asic", "--device"),
                ("tianyi-tyfca1-2p5g", "--device"),
                ("youhua-pt1500-h10-ct-2p5g", "--env"),
                ("youhua-pt1500-h10-2p5g", "--env"),
                ("youhua-pt1500-h01-2p5g", "--env"),
                ("youhua-pt1570-h10-cu-2p5g", "--device"),
                ("youhua-pt1570-h10-ct-2p5g", "--env"),
                ("youhua-pt1570-r10-4ge", "--device"),
                ("youhua-pt1570-r10-cu-4ge", "--device"),
            ] {
                args[2] = model.to_string();
                assert_eq!(
                    run(&args).unwrap_err(),
                    format!("missing required argument {required} <file>")
                );
            }
        }
    }

    #[test]
    fn pt1570_h10_ct_requires_static_conf_after_env() {
        let mut body = b"kp_ucaBaseMacAddr=fc:34:e2:d0:4c:2c\0kp_ulNumMacAddrs=11\0kp_szXponSN=YHTCE2D04C2C\0\0".to_vec();
        body.resize(128, 0xff);
        let mut env_bytes = crc::zlib(&body).to_le_bytes().to_vec();
        env_bytes.push(1);
        env_bytes.extend_from_slice(&body);

        let path = std::env::temp_dir().join(format!(
            "rtl9617c-factory-ct-env-{}.bin",
            std::process::id()
        ));
        std::fs::write(&path, &env_bytes).unwrap();
        let args = vec![
            "dump".to_string(),
            "--model".to_string(),
            "youhua-pt1570-h10-ct-2p5g".to_string(),
            "--env".to_string(),
            path.to_string_lossy().into_owned(),
        ];
        let err = run(&args).unwrap_err();
        let _ = std::fs::remove_file(&path);
        assert_eq!(err, "missing required argument --static-conf <file>");
    }
}
